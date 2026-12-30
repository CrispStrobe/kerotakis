//! Unit tests for derived aqueous species and phase tables.

use super::*;

#[test]
fn a_fresh_metal_sulfide_is_posed_amorphous_and_other_solids_keep_the_stablest() {
    // ZnS: the databases' own amorphous entries, not sphalerite.
    assert_eq!(routed_phase_for_solid("ZnS", "wateq4f"), Some("ZnS(a)"));
    assert_eq!(routed_phase_for_solid("ZnS", "minteq.v4"), Some("ZnS(am)"));
    // CuS and PbS have no amorphous entry and keep their crystal.
    assert_eq!(routed_phase_for_solid("CuS", "wateq4f"), Some("Covellite"));
    assert_eq!(routed_phase_for_solid("PbS", "wateq4f"), Some("Galena"));
    // The rule is sulfide-only: amorphous silica does not displace quartz.
    assert_eq!(fresh_precipitate_rank("SiO2", "SiO2(a)"), 0.0);
    assert_eq!(fresh_precipitate_rank("ZnS", "Sphalerite"), 0.0);
    assert!(fresh_precipitate_rank("ZnS", "ZnS(am)") < 0.0);
}

#[test]
fn a_fresh_metal_hydroxide_is_posed_amorphous_and_oxides_keep_the_crystal() {
    // Zn(OH)2: the databases' own amorphous entries, not epsilon.
    assert_eq!(
        routed_phase_for_solid("Zn(OH)2", "wateq4f"),
        Some("Zn(OH)2-a")
    );
    assert_eq!(
        routed_phase_for_solid("Zn(OH)2", "minteq.v4"),
        Some("Zn(OH)2(am)")
    );
    // Copper(II) hydroxide has its fresh entry from `complexation`.
    assert_eq!(
        routed_phase_for_solid("Cu(OH)2", "wateq4f"),
        Some("Cu(OH)2(fresh)")
    );
    assert!(fresh_precipitate_rank("Zn(OH)2", "Zn(OH)2-a") < 0.0);
    assert_eq!(fresh_precipitate_rank("Zn(OH)2", "Zn(OH)2-e"), 0.0);
    // Al(OH)3: amorphous over gibbsite on both routes; Ni(OH)2 single.
    assert_eq!(
        routed_phase_for_solid("Al(OH)3", "wateq4f"),
        Some("Al(OH)3(a)")
    );
    assert_eq!(
        routed_phase_for_solid("Al(OH)3", "minteq.v4"),
        Some("Al(OH)3(am)")
    );
    assert_eq!(
        routed_phase_for_solid("Ni(OH)2", "wateq4f"),
        Some("Ni(OH)2")
    );
    // An oxide is not a hydroxide: zinc oxide keeps zincite.
    assert_eq!(fresh_precipitate_rank("ZnO", "ZnO(a)"), 0.0);
}

#[test]
fn corpus_a_ferric_sulfate_ammonium_alum_and_calcium_acetate_roles() {
    // A database defines this solid, so it is posed as that phase with
    // the same ions, not dissolved without limit.
    let mut ferric = match role("Fe2(SO4)3") {
        Some(DerivedRole::Mineral { elements, .. }) => elements.clone(),
        other => panic!("expected the database phase, got {other:?}"),
    };
    ferric.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(ferric
        .iter()
        .any(|(el, n)| el == "Fe(3)" && (*n - 2.0).abs() < 1e-9));
    let mut alum = dissolves("NH4Fe(SO4)2·12H2O");
    alum.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(alum
        .iter()
        .any(|(el, n)| el == "Fe(3)" && (*n - 1.0).abs() < 1e-9));
    assert!(matches!(
        role("Ca(CH3COO)2"),
        Some(DerivedRole::Dissolves(_))
    ));
}

#[test]
fn a_bulk_salt_without_a_solubility_datum_follows_the_solubility_rules() {
    for salt in [
        "FeCl3·6H2O",
        "FeCl2·4H2O",
        "Fe(NO3)3·9H2O",
        "Al(NO3)3·9H2O",
        "AlCl3·6H2O",
        "CuCl2·2H2O",
        "Cu(NO3)2·3H2O",
        "BaCl2·2H2O",
        "SrCl2·6H2O",
        "Mg(NO3)2·6H2O",
        "Ca(NO3)2·4H2O",
        "Na2S2O3·5H2O",
        "Na3PO4·12H2O",
        "NaCH3COO·3H2O",
        "Pb(CH3COO)2·3H2O",
        "Zn(CH3COO)2·2H2O",
        "NH4Fe(SO4)2·12H2O",
    ] {
        assert!(
            matches!(role(salt), Some(DerivedRole::Dissolves(_))),
            "{salt}: {:?}",
            role(salt)
        );
    }
    // Insoluble salts, oxides and molecules must not dissolve entirely.
    for solid in [
        "CaF2",
        "SrCO3",
        "FeO",
        "TiO2",
        "Bi2O3",
        "camphor",
        "cholesterol",
    ] {
        assert!(
            !matches!(role(solid), Some(DerivedRole::Dissolves(_))),
            "{solid}: {:?}",
            role(solid)
        );
    }
    let books = |parts: &[(&str, f64)]| {
        soluble_by_ion_rules(
            &parts
                .iter()
                .map(|(e, n)| (e.to_string(), *n))
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(books(&[("Ba", 1.0), ("S(6)", 1.0)]), Some(false));
    assert_eq!(books(&[("Pb", 1.0), ("I", 2.0)]), Some(false));
    assert_eq!(books(&[("K", 2.0), ("Cr(6)", 1.0)]), Some(true));
    assert_eq!(books(&[("Pb", 1.0), ("Cr(6)", 1.0)]), Some(false));
    assert_eq!(books(&[("C", 1.0)]), None);
}

fn dissolves(key: &str) -> Vec<(String, f64)> {
    match role(key) {
        Some(DerivedRole::Dissolves(c)) => c.clone(),
        other => panic!("{key}: expected Dissolves, got {other:?}"),
    }
}

/// What a salt is booked as, whether or not a database has its crystal.
fn booked(key: &str) -> Vec<(String, f64)> {
    match role(key) {
        Some(DerivedRole::Dissolves(c)) => c.clone(),
        Some(DerivedRole::Mineral { elements, .. }) => elements.clone(),
        other => panic!("{key}: expected a salt, got {other:?}"),
    }
}

/// A condensed gas is not a mineral, and the matcher must not make
/// one of it.
///
/// `registry_solid_matching` pairs registry solids with database
/// phases by composition, and `dry_ice` is a registry solid whose
/// formula is CO2. Without the guard above, any database phase
/// written with one carbon and two oxygens would have adopted it —
/// and a carbonate solution could then precipitate "dry ice" at
/// 25 °C, which is not a saturation index, it is a category error.
/// This test walks the whole matched set rather than checking dry ice
/// alone, so the next condensed gas the shelf gains is covered before
/// anyone thinks about it.
#[test]
fn a_condensed_gas_is_never_a_database_mineral() {
    use kerotakis_core::phase_route::is_condensed_gas;
    // The predicate has to mean something, or the loop below passes
    // by being vacuous.
    assert!(
        is_condensed_gas("dry_ice"),
        "dry ice must be recognised as the condensed phase of a shipped gas"
    );
    assert!(!is_condensed_gas("CaCO3"), "chalk is a mineral");
    assert!(!is_condensed_gas("CO2"), "the gas itself is not condensed");

    for phase in derived().all_phases.iter().chain(&derived().phases) {
        assert!(
            !is_condensed_gas(phase.species),
            "{} was paired with the database phase {}",
            phase.species,
            phase.name
        );
    }
    assert!(
        !matches!(role("dry_ice"), Some(DerivedRole::Mineral { .. })),
        "dry ice must not carry a mineral role: {:?}",
        role("dry_ice")
    );
}

#[test]
fn cuprite_is_named_without_inventing_aqueous_copper_i_coverage() {
    assert_eq!(
        registry_solid_for(&parse_formula("Cu2O").unwrap(), 0.0),
        Some("Cu2O")
    );
    assert!(
        role("Cu2O").is_none(),
        "Cu(I) oxide must not book as Cu(II)"
    );
    assert!(!candidate_phases().iter().any(|p| p.species == "Cu2O"));
    for tag in ["wateq4f", "minteq.v4"] {
        assert_eq!(defined_phase_for_solid("Cu2O", tag), Some("Cuprite"));
        assert_eq!(
            routed_phase_for_solid("Cu2O", tag),
            None,
            "database presence must not grant Cu(I) aqueous admission"
        );
    }
    assert_eq!(defined_phase_for_solid("Cu2O", "unknown-route"), None);
    let rows = mineral_crosswalk();
    let cuprite = rows.iter().find(|r| r.species == "Cu2O").unwrap();
    assert!(cuprite.phases.iter().any(|(_, name)| name == "Cuprite"));
    assert!(!cuprite.posable);
    assert!(!cuprite.reviewed_solubility);
    // A positive companion prevents a blanket copper-oxide exclusion.
    assert!(rows.iter().find(|r| r.species == "CuO").unwrap().posable);
    for row in rows {
        assert_eq!(
            row.posable,
            candidate_phases().iter().any(|p| p.species == row.species),
            "crosswalk must describe actual aqueous admission for {}",
            row.species
        );
    }
}

#[test]
fn roles_are_derived_correctly() {
    // Minerals found by formula match, stablest polymorph chosen.
    for (key, phase) in [
        ("NaCl", "Halite"),
        ("AgCl", "Cerargyrite"),
        ("CaCO3", "Calcite"),
        ("gypsum", "Gypsum"),
    ] {
        match role(key) {
            Some(DerivedRole::Mineral { phase: p, .. }) => assert_eq!(p, phase, "{key}"),
            other => panic!("{key}: expected Mineral, got {other:?}"),
        }
    }

    // Freely-soluble compounds decomposed by group + residue.
    assert_eq!(
        dissolves("AgNO3"),
        vec![("N(5)".into(), 1.0), ("Ag".into(), 1.0)]
    );
    assert_eq!(dissolves("HCl"), vec![("Cl".into(), 1.0)]);
    assert_eq!(dissolves("NaOH"), vec![("Na".into(), 1.0)]);
    assert_eq!(
        dissolves("CaCl2"),
        vec![("Ca".into(), 1.0), ("Cl".into(), 2.0)]
    );
    assert_eq!(dissolves("H3PO4"), vec![("P".into(), 1.0)]);
    assert_eq!(dissolves("CH3COOH"), vec![("Acetate".into(), 1.0)]);
    // NaHCO3 may be Nahcolite-backed (derived from the databases) or
    // freely soluble; either way its elements are Na + C.
    let mut nahco3: Vec<String> = match role("NaHCO3").expect("NaHCO3 has a role") {
        DerivedRole::Dissolves(c) | DerivedRole::Mineral { elements: c, .. } => {
            c.iter().map(|(el, _)| el.clone()).collect()
        }
        DerivedRole::Solvent => panic!("NaHCO3 is not the solvent"),
    };
    nahco3.sort();
    assert_eq!(nahco3, vec!["C".to_string(), "Na".to_string()]);

    // Ions map through their formulas.
    assert_eq!(dissolves("SO4-2"), vec![("S(6)".into(), 1.0)]);
    assert_eq!(dissolves("HCO3-"), vec![("C".into(), 1.0)]);

    // BRD-012.S02. Ammonium is a valence-carrying group like an
    // oxyanion: the nitrogen goes in reduced, not as the nitrate
    // master species an untagged "N" would select.
    assert_eq!(
        booked("NH4Cl"),
        vec![("N(-3)".into(), 1.0), ("Cl".into(), 1.0)]
    );
    assert_eq!(dissolves("NH4+"), vec![("N(-3)".into(), 1.0)]);
    // Sweep D: two ammonium units are a cation, not a free acid.
    let mut sulfate = booked("(NH4)2SO4");
    sulfate.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(sulfate, vec![("N(-3)".into(), 2.0), ("S(6)".into(), 1.0)]);
    // A metal halide's stoichiometry fixes the metal's oxidation
    // state — three chlorides mean iron(III), whatever this lab's
    // default for bare iron is.
    assert_eq!(
        dissolves("FeCl3"),
        vec![("Cl".into(), 3.0), ("Fe(3)".into(), 1.0)]
    );
    // …and only where the halide says so: the sulfate is still the
    // lab's iron(II).
    assert_eq!(
        dissolves("FeSO4"),
        vec![("S(6)".into(), 1.0), ("Fe(2)".into(), 1.0)]
    );
    // Barium is not redox-active in these databases, so no tag.
    assert_eq!(
        dissolves("BaCl2"),
        vec![("Ba".into(), 1.0), ("Cl".into(), 2.0)]
    );
    assert_eq!(dissolves("Ba(OH)2"), vec![("Ba".into(), 1.0)]);

    // Ammonia is reduced nitrogen, exactly as ammonium is. This used
    // to assert `is_none()` — the gap was documented as though it were
    // a limit, and it was a missing table row: both shipped databases
    // that carry nitrogen speciate `NH4+ = NH3 + H+`.
    assert_eq!(dissolves("NH3"), vec![("N(-3)".into(), 1.0)]);
    // And the ordering that makes that safe. Group extraction is
    // greedy, so NH3 taken before NH4 would strip the base out of
    // ammonium chloride and leave a proton behind — booking a school
    // salt as ammonia plus hydrochloric acid. One ammonium, one
    // chloride, no stray hydrogen.
    assert_eq!(
        booked("NH4Cl"),
        vec![("N(-3)".into(), 1.0), ("Cl".into(), 1.0)]
    );

    // Bleach is NOT on this list any more, and the comment that used
    // to put it here is why it is worth saying so. It claimed that
    // "every `.dat` vendored with iphreeqc was searched by name on
    // 2026-09-03 for HClO, ClO-, Cl(1) and the word hypochlorite: not
    // one of them defines the species". llnl.dat, in this repository,
    // defines all three spellings — `Cl(1)  ClO-` at line 107, the
    // formation at 898, `H+ + ClO- = HClO  log_k 7.5692` at 4493. The
    // `o > h` guard's refusal was sound and is still what refuses
    // NaClO3; the claim built on top of it was not. Bleach dissolves as
    // sodium and hypochlorite now.
    assert_eq!(
        dissolves("NaOCl"),
        vec![("Hypochlorite".into(), 1.0), ("Na".into(), 1.0)]
    );
    assert_eq!(dissolves("ClO-"), vec![("Hypochlorite".into(), 1.0)]);
    assert_eq!(dissolves("HClO"), vec![("Hypochlorite".into(), 1.0)]);

    // And the thing `extract_hypochlorite` exists to protect. Atacamite
    // is Cu2ClH3O3 — a hydroxychloride, not an oxychlorine — and the
    // first version of this, a greedy `ClO` group in
    // `oxyanion_groups`, took its chloride and one of its three
    // hydroxide oxygens and called them hypochlorite. The phase lost
    // its registry match and `copper-patina.lab` went back to saying
    // nothing could precipitate. The databases are full of the same
    // shape: `Zn2(OH)3Cl`, `CdOHCl`, `Pb2(OH)3Cl`.
    assert!(
        matches!(role("atacamite"), Some(DerivedRole::Mineral { .. })),
        "atacamite is a mineral, not a hypochlorite salt: {:?}",
        role("atacamite")
    );

    // Honestly unmappable: organics (residual C), gases.
    assert!(role("ethanol").is_none());
    assert!(role("Cl2").is_none());
    // These roles describe already-aqueous analytical feeds. Physical
    // gas portions still enter through the separate finite-gas owner.
    assert_eq!(dissolves("CO2"), vec![("C".into(), 1.0)]);
    assert_eq!(dissolves("HBr"), vec![("Br".into(), 1.0)]);
}

#[test]
fn bookings_cover_every_derivable_element() {
    // Every element any derived role can produce must have a booking ion
    // that exists in the registry.
    let mut elements: Vec<String> = Vec::new();
    // Bulk reagents count: checking only the curated rows let
    // sodium fluoride and lithium chloride panic on dissolving.
    for s in species::all_species() {
        match role(s.key) {
            Some(DerivedRole::Dissolves(c)) | Some(DerivedRole::Mineral { elements: c, .. }) => {
                for (el, _) in c {
                    if !elements.contains(el) {
                        elements.push(el.clone());
                    }
                }
            }
            _ => {}
        }
    }
    let missing: Vec<_> = elements
        .iter()
        .filter(|el| booking_ion(el).is_none())
        .collect();
    assert!(missing.is_empty(), "no booking ion for {missing:?}");
    for el in &elements {
        let ion = booking_ion(el).unwrap_or_else(|| panic!("no booking ion for {el}"));
        assert!(
            species::lookup_key(ion).is_some(),
            "booking ion {ion} for {el} missing from registry"
        );
    }
}

#[test]
fn phase_table_is_derived() {
    let sylvite = phase_by_name("Sylvite").expect("Sylvite derived from pitzer");
    assert_eq!(sylvite.species, "KCl");
    let gypsum = phase_by_name("Gypsum").expect("Gypsum derived");
    assert_eq!(gypsum.waters, 2.0);
    let epsomite = phase_by_name("Epsomite").expect("Epsomite derived");
    assert_eq!(epsomite.species, "epsomite");
    assert_eq!(epsomite.waters, 7.0);
    // BRD-012.S02: the sulfate test's solid is the database's own
    // Barite phase, paired to the registry by formula alone.
    let barite = phase_by_name("Barite").expect("Barite derived from wateq4f");
    assert_eq!(barite.species, "BaSO4");
    assert_eq!(barite.waters, 0.0);
    assert!(candidate_phases().iter().any(|p| p.name == "Barite"));
    // Aragonite lost the polymorph dedupe to calcite, so it is not a
    // *candidate* — but it stays resolvable by name, because readback
    // must be able to name whatever polymorph a routed database posed.
    assert!(!candidate_phases().iter().any(|p| p.name == "Aragonite"));
    let aragonite = phase_by_name("Aragonite").expect("polymorphs stay resolvable");
    assert_eq!(aragonite.species, "CaCO3");
    assert!(phase_by_name("Calcite").is_some());
}

/// Pinned to the vendored databases. These numbers are rendered to the
/// reader, so a vendor bump that moves them should be noticed and the
/// sentence re-read, not silently re-printed.
///
/// Re-pinned 672 → 683 on 2026-08-23 (OPT-8): the unified formula
/// parser reads nested parentheses and decimal solid-solution
/// occupancies the old dbindex parser was blind to — eleven real
/// minerals (the cobalt ammine complexes, jarosite and its
/// hydronium/sodium family, the autunites) joined the index, each
/// hand-verified against its formula.
///
/// 690 → 699 on 2026-12-23: the nine oxalates of `oxalate-minteq.dat`;
/// 703 with two sulfites, boric acid and fresh iron(II) carbonate.
/// Thermonatrite joins pitzer and is then in all three. 705 with the
/// crystals of ammonium chloride and sulfate on pitzer, 706 with ammonium
/// hydrogencarbonate on the other two, 707 with calcium sulfite without water, 710 with the
/// crystals of benzoic, salicylic and phthalic acid, 712 with aspirin and
/// silica gel, which is in all three, 713 with fresh
/// copper(II) hydroxide, 714 with silver iodate, 719 with phenol,
/// 2-naphthol, vanillin, paracetamol and liquid aniline.
///
/// Shared 25 → 122 on 2026-12-25: pitzer takes the solids of its metals from
/// the other two (`brine_metals`).
#[test]
fn phase_coverage_reports_how_little_the_datasets_share() {
    let c = phase_coverage();
    assert_eq!(c.total, 719, "distinct minerals across all three datasets");
    assert_eq!(c.shared, 140, "minerals every dataset defines");
    assert_eq!(
        c.per_database,
        vec![("wateq4f", 301), ("minteq.v4", 581), ("pitzer", 311)]
    );
    // Gases are excluded, and one of them would otherwise land in the
    // shared count: all three datasets define CO2(g). Counting phases
    // rather than minerals reads as 23 of 712, which overstates both
    // the agreement and the shelf it is agreement about.
    let idx: Vec<_> = DB_TAGS.iter().map(|t| index_for(t)).collect();
    let mut every: BTreeSet<&str> = BTreeSet::new();
    for i in &idx {
        every.extend(i.phases.keys().map(String::as_str));
    }
    // 696 → 707 with OPT-8: the same eleven parser-dividend minerals,
    // counted here before polymorph dedupe.
    // The reviewed HBr gas adds one phase, not a shelf mineral; so
    // does the Goldberg-Parker SO2(g) on minteq.v4 (708 -> 709). The
    // hexacyanoferrate slice adds seven precipitates (709 -> 716), the
    // oxalate slice nine (716 -> 725); two sulfites, boric acid and
    // fresh iron(II) carbonate follow (725 -> 729), and
    // the two ammonium salts (729 -> 731), then the hydrogencarbonate (732)
    // and calcium sulfite without water (733), then three acids (736),
    // aspirin and silica gel (738), and fresh copper(II) hydroxide (739),
    // and silver iodate (740), and four phenols with aniline (745).
    assert_eq!(every.len(), 745, "phases, gases included");
    assert_eq!(every.iter().filter(|n| n.ends_with("(g)")).count(), 26);
    assert!(
        idx.iter().all(|i| i.has_phase("CO2(g)")),
        "CO2(g) is shared by all three, so it inflates the shared count"
    );
    // The point the renderer needs to be able to make: agreement is the
    // exception, so three answers are partly about three different
    // shelves of admissible solids. One in six since the brines have metals.
    assert!(c.shared * 5 < c.total);
}

#[test]
fn citric_acid_is_one_citrate_and_not_two_acetates() {
    // C6H8O7 admits two whole C2H3O2 units by arithmetic, which is
    // why the citrate row has to come first in the group table. What
    // the databases actually define is Citrate: minteq.v4, and the brine
    // dataset through `complexation::ADDED_ANIONS_PITZER`.
    assert_eq!(dissolves("citric_acid"), vec![("Citrate".into(), 1.0)]);
    for (tag, defined) in [("minteq.v4", true), ("pitzer", true), ("wateq4f", false)] {
        assert_eq!(index_for(tag).has_element("Citrate"), defined, "{tag}");
    }
    // The citrate the solve books back has to be a registry species,
    // or the rebuild panics instead of returning the mass.
    assert_eq!(booking_ion("Citrate"), Some("C6H5O7-3"));
}

#[test]
fn sugars_and_malic_acid_are_not_decomposed_into_acetate() {
    // The free-acid guard. Each of these is a whole number of acetate
    // units plus protons, and before the guard each of them entered
    // solution as acetate and acidified it:
    //   glucose/fructose C6H12O6 = 3 x C2H3O2 + 3 H
    //   malic acid       C4H6O5  = 2 x C2H3O2 + O
    // None of them has a cation to balance those units, so none of
    // them is that salt.
    //   lactic acid      C3H6O3  = one and a half acetate units, which
    //                              is not a whole number of them, so
    //                              the arithmetic cannot even reach for
    //                              the salt — and the residue rules
    //                              reject the leftover carbon anyway.
    // Lactic acid is NOT in this list any more, and the distinction is
    // the point of the guard rather than an exception to it. The guard
    // rejects a molecule that would enter as SEVERAL anion skeletons —
    // glucose as three acetates, malic acid as two — because a free
    // acid carries one. Lactic acid carries exactly one lactate, so it
    // was never the arithmetic-dressed-as-speciation case; it was
    // simply an anion no loaded database defined. Now that
    // `databases::minteq_v4()` defines it, the honest answer is one
    // lactate, and `lactate_is_defined_in_exactly_one_loaded_database`
    // asserts it.
    for key in ["glucose", "fructose"] {
        assert!(
            role(key).is_none(),
            "{key} must have no derived aqueous role, got {:?}",
            role(key)
        );
    }
    assert_eq!(dissolves("malic_acid"), vec![("Malate".into(), 1.0)]);
    // Cellulose has none either, but for the ordinary reason: its
    // residue simply is not derivable.
    assert!(role("cellulose").is_none());
    // The guard must not have cost the salts anything: a real acetate
    // and a real acetate salt still decompose.
    assert_eq!(dissolves("CH3COOH"), vec![("Acetate".into(), 1.0)]);
    assert_eq!(
        dissolves("NaOAc"),
        vec![("Acetate".into(), 1.0), ("Na".into(), 1.0)]
    );
    // And lactic acid enters as ONE lactate, not as an acetate unit
    // plus a leftover the residue rules would have to swallow.
    assert_eq!(dissolves("lactic_acid"), vec![("Lactate".into(), 1.0)]);
}

#[test]
fn oxalate_is_read_from_its_salts_and_from_nothing_else() {
    assert_eq!(dissolves("H2C2O4"), vec![("Oxalate".into(), 1.0)]);
    let indexes = || ["wateq4f", "minteq.v4", "pitzer"].map(index_for);
    for (formula, others) in [
        ("Na2C2O4", vec![("Na", 2.0)]),
        ("KHC2O4", vec![("K", 1.0)]),
        ("(NH4)2C2O4", vec![("N(-3)", 2.0)]),
        ("CaC2O4", vec![("Ca", 1.0)]),
    ] {
        let mut want = vec![("Oxalate".to_string(), 1.0)];
        want.extend(others.into_iter().map(|(e, n)| (e.to_string(), n)));
        want.sort_by(|a, b| a.0.cmp(&b.0));
        let mut got = derive_contribution(formula, indexes()).expect(formula);
        got.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(got, want, "{formula}");
    }
    // Two carbonates, two formates and an acetate hold the same atoms.
    for formula in ["CaMg(CO3)2", "Ca(HCO3)2", "Ca(HCOO)2", "NaCH3COO"] {
        let got = derive_contribution(formula, indexes()).unwrap_or_default();
        assert!(
            !got.iter().any(|(e, _)| e == "Oxalate"),
            "{formula}: {got:?}"
        );
    }
}

#[test]
fn malate_is_defined_for_dilute_water_and_for_brines() {
    // Malic acid's two carboxyl protons are now modelled by the reviewed
    // malate extension on minteq.v4, the same shape as lactate.
    assert!(
        index_for("minteq.v4").has_element("Malate"),
        "the malate extension is not reaching the parsed minteq.v4 index"
    );
    assert!(
        index_for("pitzer").has_element("Malate"),
        "a brine keeps its own model beside a little malate"
    );
    assert!(!index_for("wateq4f").has_element("Malate"));
    assert!(
        !UNSPECIATED_ACIDS.iter().any(|(k, _)| *k == "malic_acid"),
        "malic acid can be speciated; it must leave UNSPECIATED_ACIDS"
    );
}

#[test]
fn lactate_is_defined_for_dilute_water_and_for_brines() {
    // This test used to assert the opposite, and said so: "if a loaded
    // database ever gains the species this test says the refusal must
    // go." It has, so it did.
    //
    // The species is not in the vendored file. `databases::minteq_v4()`
    // is minteq.v4 plus one reviewed lactate definition, taken from
    // llnl-organics' own log K — see that constant for why the
    // enthalpy is deliberately left behind. `databases::pitzer()` has the
    // same definition for the little of it a brine may hold; wateq4f must
    // not silently acquire it.
    assert!(
        index_for("minteq.v4").has_element("Lactate"),
        "the lactate extension is not reaching the parsed index — a \
         species the engine has and the ledger does not is worse than \
         one neither has"
    );
    assert!(index_for("pitzer").has_element("Lactate"));
    assert!(!index_for("wateq4f").has_element("Lactate"));
    // And the refusal is gone, because the acidity is modelled now.
    assert!(
        !UNSPECIATED_ACIDS.iter().any(|(k, _)| *k == "lactic_acid"),
        "lactic acid can be speciated; its UNSPECIATED_ACIDS row is a \
         false statement about what this bench cannot do"
    );
    // Malate has also left UNSPECIATED_ACIDS.
    assert!(!UNSPECIATED_ACIDS.iter().any(|(k, _)| *k == "malic_acid"));
}

/// EXP-57: the atmospheric CO2 pressure exists in two places now —
/// here as a log10, because a saturation index is what PHREEQC wants,
/// and in `kerotakis_core::clock` as an absolute pressure, because
/// that is what a rate multiplies. They are ONE physical constant, and
/// somebody editing either has no way to see the other. This notices.
///
/// The same discipline as the enthalpy basis: a number that has been
/// derived a second way is only trustworthy while something still
/// compares the two.
#[test]
fn the_atmospheric_co2_pressure_agrees_with_the_clock() {
    let (_, _, log_p) = ATMOSPHERIC
        .iter()
        .find(|(phase, ..)| *phase == "CO2(g)")
        .expect("CO2 is the atmospheric reservoir");
    let as_atm = 10f64.powf(*log_p);
    let clock = kerotakis_core::clock::ATMOSPHERIC_CO2_ATM;
    assert!(
        (as_atm - clock).abs() < clock * 1e-3,
        "10^{log_p} is {as_atm} atm but the gas-exchange clock drives \
         at {clock} atm; they are the same constant"
    );
}

fn sulfide_contribution(formula: &str) -> Option<Vec<(String, f64)>> {
    let d = derived();
    let indexes = [&d.wateq4f, &d.minteq, &d.pitzer];
    derive_contribution(formula, indexes)
}

/// Reduced sulfur reaches solution only through an explicit,
/// charge-balanced monosulfide formula. Elemental sulfur, pyrite and
/// polysulfides stay refused, and the sulfoxy rules keep their own
/// formulas. See `extract_sulfide`.
#[test]
fn monosulfides_map_to_s_minus_2_and_nothing_else_does() {
    assert!(index_for("wateq4f").has_element("S(-2)"));
    assert!(index_for("minteq.v4").has_element("S(-2)"));
    assert_eq!(
        sulfide_contribution("H2S"),
        Some(vec![("S(-2)".into(), 1.0)])
    );
    assert_eq!(
        sulfide_contribution("Na2S"),
        Some(vec![("S(-2)".into(), 1.0), ("Na".into(), 2.0)])
    );
    assert_eq!(
        sulfide_contribution("NaHS"),
        Some(vec![("S(-2)".into(), 1.0), ("Na".into(), 1.0)])
    );
    // Redox-active cations keep the state the lab books them as.
    assert_eq!(
        sulfide_contribution("FeS"),
        Some(vec![("S(-2)".into(), 1.0), ("Fe(2)".into(), 1.0)])
    );
    for formula in ["ZnS", "PbS", "CuS"] {
        let c = sulfide_contribution(formula).unwrap_or_else(|| panic!("{formula}"));
        assert!(c.contains(&("S(-2)".into(), 1.0)), "{formula}: {c:?}");
    }
    // Refused: elemental sulfur, disulfides, a copper(I) sulfide the
    // lab cannot book, and sulfoxy salts that other rules own.
    for formula in ["S", "S8", "FeS2", "Na2S2", "Cu2S"] {
        let c = sulfide_contribution(formula);
        assert!(
            !c.iter().flatten().any(|(el, _)| el == "S(-2)"),
            "{formula} must not book sulfide: {c:?}"
        );
    }
    assert_eq!(sulfide_contribution("S"), None);
    assert_eq!(sulfide_contribution("FeS2"), None);
    assert_eq!(
        sulfide_contribution("Na2SO4"),
        Some(vec![("S(6)".into(), 1.0), ("Na".into(), 2.0)])
    );
    assert_eq!(
        sulfide_contribution("Na2SO3"),
        Some(vec![("Sulfite".into(), 1.0), ("Na".into(), 2.0)])
    );
}

/// Sodium sulfide is the shelf's sulfide source: the anhydrous salt
/// books one S(-2) and two sodiums, the aqueous-basis ion `HS-` is the
/// S(-2) booking ion and books as S(-2) itself, and nothing else on the
/// shelf's sulfur does (elemental sulfur, sulfate, sulfite and thiosulfate
/// keep their own roles or none). The gas books as what it gives the water.
#[test]
fn sodium_sulfide_books_reduced_sulfur_and_nothing_else_does() {
    match role("Na2S") {
        Some(DerivedRole::Dissolves(c)) => {
            assert_eq!(
                *c,
                vec![("S(-2)".to_string(), 1.0), ("Na".to_string(), 2.0)]
            )
        }
        other => panic!("Na2S role {other:?}"),
    }
    assert_eq!(booking_ion("S(-2)"), Some("HS-"));
    match role("HS-") {
        Some(DerivedRole::Dissolves(c)) => assert_eq!(*c, vec![("S(-2)".to_string(), 1.0)]),
        other => panic!("HS- role {other:?}"),
    }
    assert!(!matches!(role("S"), Some(DerivedRole::Dissolves(_))));
    for key in ["H2S(aq)", "S-2", "hydrogen_sulfide"] {
        match role(key) {
            Some(DerivedRole::Dissolves(c)) => {
                assert_eq!(*c, vec![("S(-2)".to_string(), 1.0)], "{key}")
            }
            other => panic!("{key} role {other:?}"),
        }
    }
    assert_eq!(
        protonation_split("S(-2)"),
        Some(&[("H2S", "H2S(aq)"), ("HS-", "HS-"), ("S-2", "S-2")][..])
    );
    // The metal sulfides of the C1 sulfur lane (covellite, galena,
    // sphalerite; 2026-11-24) are S(-2) minerals by definition, and so
    // is troilite, FeS (sweep-B, 2026-12-01). Chalcocite, Cu2S, is not
    // booked: the lab has no copper(I).
    let metal_sulfides = ["CuS", "PbS", "ZnS", "FeS"];
    for s in species::REGISTRY {
        if metal_sulfides.contains(&s.key) {
            continue;
        }
        if matches!(
            s.key,
            "Na2S" | "HS-" | "H2S(aq)" | "S-2" | "hydrogen_sulfide"
        ) {
            continue;
        }
        if let Some(DerivedRole::Dissolves(c)) | Some(DerivedRole::Mineral { elements: c, .. }) =
            role(s.key)
        {
            assert!(
                !c.iter().any(|(el, _)| el == "S(-2)"),
                "{} books S(-2) unexpectedly",
                s.key
            );
        }
    }
}

/// The open-boundary hydrogen sulfide sink keys on reduced sulfur only.
/// Sulfate (`S(6)`), sulfite and thiosulfate never admit it; carbon
/// dioxide's ungated row is unchanged. Not executed in the authoring
/// lane (no compiler run); expected to pass by reading.
#[test]
fn hydrogen_sulfide_room_sink_is_gated_on_reduced_sulfur_only() {
    let own = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let (_, key, log_p) = ATMOSPHERIC
        .iter()
        .find(|(phase, ..)| *phase == "H2S(g)")
        .expect("H2S(g) row");
    assert_eq!(*key, "hydrogen_sulfide");
    assert_eq!(*log_p, -12.0);
    let gas = species::lookup_key(key).expect("registry hydrogen sulfide");
    assert_eq!(gas.formula, "H2S");
    assert!(atmospheric_row_applies("H2S(g)", &own(&["Na", "S(-2)"])));
    for other in [
        own(&["Na", "S(6)"]),
        own(&["Na", "Sulfite"]),
        own(&["Na", "Thiosulfate"]),
        own(&["S"]),
        own(&[]),
    ] {
        assert!(!atmospheric_row_applies("H2S(g)", &other), "{other:?}");
    }
    assert!(atmospheric_row_applies("CO2(g)", &own(&["C"])));
    assert!(!atmospheric_row_applies("CO2(g)", &own(&["Na"])));
    assert_eq!(atmospheric_gate("CO2(g)"), None);
    // Both sulfide routes carry the native phase the row names.
    for tag in ["wateq4f", "minteq.v4"] {
        assert!(index_for(tag).has_phase("H2S(g)"), "{tag}");
    }
}

/// A basic nitrate holds nitrate and hydroxide, not ammonia.
#[test]
fn a_basic_nitrate_is_no_ammine() {
    let Some(DerivedRole::Mineral { phase, elements }) = role("Cu2(OH)3NO3") else {
        panic!("no mineral");
    };
    assert_eq!(phase, "Cu2(OH)3NO3");
    let of = |key: &str| elements.iter().find(|(el, _)| el == key).map(|(_, n)| *n);
    assert_eq!(
        (of("N(5)"), of("Cu(2)")),
        (Some(1.0), Some(2.0)),
        "{elements:?}"
    );
}

#[test]
fn fallback_ranks_with_the_destination_constants() {
    // Shared names, but opposite log K order in the destination.
    let mut db = DbIndex::default();
    let mut phases = Vec::new();
    for (name, source, destination) in [("Calcite", -9., -7.), ("Aragonite", -8., -8.)] {
        let mut phase = phase_by_name(name).unwrap().clone();
        phase.log_k = Some(source);
        let mut info = index_for("wateq4f").phases[name].clone();
        info.log_k = Some(destination);
        db.phases.insert(name.into(), info);
        phases.push(phase);
    }
    assert_eq!(ranked_phases(&db, &phases)[0].name, "Aragonite");
}
