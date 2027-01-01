use super::*;
use crate::databases;

#[test]
fn parses_the_three_databases() {
    let wateq = DbIndex::parse(databases::WATEQ4F);
    let minteq = DbIndex::parse(databases::minteq_v4());
    let pitzer = DbIndex::parse(databases::PITZER);

    // Element coverage drives routing — derived, not listed.
    assert!(pitzer.has_element("Na") && pitzer.has_element("Ca"));
    assert!(!pitzer.has_element("N(5)") && !pitzer.has_element("Ag"));
    assert!(minteq.has_element("Acetate"));
    assert!(!wateq.has_element("Acetate"));
    assert!(wateq.has_element("P"));

    // Phase availability — derived.
    assert!(pitzer.has_phase("Sylvite"));
    assert!(!wateq.has_phase("Sylvite"));
    assert!(wateq.has_phase("Calcite") && minteq.has_phase("Calcite"));

    // Stoichiometry from the dissolution equations.
    let gypsum = &wateq.phases["Gypsum"];
    assert_eq!(gypsum.waters, 2.0, "CaSO4:2H2O carries two waters");
    assert!(gypsum.elements.iter().any(|(e, n)| e == "Ca" && *n == 1.0));
    assert!(gypsum
        .elements
        .iter()
        .any(|(e, n)| e == "S(6)" && *n == 1.0));

    let halite = &wateq.phases["Halite"];
    assert_eq!(halite.formula, "NaCl");

    // Polymorph choice: the stable form has the lower log_k.
    let calcite = wateq.phases["Calcite"].log_k.expect("calcite log_k");
    let aragonite = wateq.phases["Aragonite"].log_k.expect("aragonite log_k");
    assert!(
        calcite < aragonite,
        "calcite ({calcite}) is less soluble than aragonite ({aragonite})"
    );

    // Gas phases identified.
    assert!(wateq.phases["CO2(g)"].is_gas);
}

#[test]
fn formula_parser_handles_the_registry() {
    let f = parse_formula("CaCO3").unwrap();
    assert_eq!(f["Ca"], 1.0);
    assert_eq!(f["C"], 1.0);
    assert_eq!(f["O"], 3.0);
    let (base, waters) = split_hydrate("CaSO4·2H2O");
    assert_eq!(base, "CaSO4");
    assert_eq!(waters, 2.0);
    let f = parse_formula("Ca(NO3)2").unwrap();
    assert_eq!(f["N"], 2.0);
    assert_eq!(f["O"], 6.0);
    // Charge and state suffixes ignored.
    assert_eq!(parse_formula("SO4-2").unwrap()["S"], 1.0);
    assert_eq!(parse_formula("NH3(aq)").unwrap()["N"], 1.0);
}

mod delta_h_tests {
    use super::*;

    fn minteq() -> DbIndex {
        DbIndex::parse(crate::databases::minteq_v4())
    }

    #[test]
    fn inline_constants_and_heats_survive_statement_and_comment_boundaries() {
        let db = DbIndex::parse(crate::databases::PITZER);
        let calcite = &db.phases["Calcite"];
        assert_eq!(calcite.log_k, Some(-8.44));
        assert!((calcite.delta_h_kj.unwrap() + 12.287_557_49).abs() < 1e-5);
        assert_eq!(db.species_delta_h_kj["HCO3-"], -3.561 * 4.184);
        assert_eq!(db.species_delta_h_kj["CO2"], -5.738 * 4.184);
        assert_eq!(db.phases["CO2(g)"].delta_h_kj, Some(-20.19));
        let compact = DbIndex::parse(
            b"PHASES
Calcite
 CaCO3 = CO3-2 + Ca+2
 log_k -8.44;-delta_h -2.94 kcal # note; delta_h 99
Aragonite
 CaCO3 = CO3-2 + Ca+2
 log_k -8.336 # note; delta_h 99
END
",
        );
        assert_eq!(compact.phases["Calcite"].delta_h_kj, Some(-2.94 * 4.184));
        assert!(compact.phases["Aragonite"].delta_h_kj.is_none());
    }

    /// The unit is optional and the two databases disagree about it, so
    /// the conversion is the part worth pinning: a missed `kcal` is a
    /// silent factor of 4.184 and lands in the range a real answer would.
    #[test]
    fn delta_h_is_normalised_to_kilojoules() {
        assert_eq!(parse_delta_h(&["delta_h", "4.06", "kJ"]), Some(4.06));
        assert_eq!(parse_delta_h(&["delta_h", "4.06"]), Some(4.06));
        let kcal = parse_delta_h(&["delta_h", "3.72", "kcal"]).expect("kcal");
        assert!((kcal - 15.56448).abs() < 1e-6, "{kcal}");
        assert_eq!(parse_delta_h(&["delta_h", "1000", "J"]), Some(1.0));
        // A unit we do not know is not a unit we may guess at.
        assert_eq!(parse_delta_h(&["delta_h", "4.06", "furlongs"]), None);
        assert_eq!(parse_delta_h(&["delta_h", "not-a-number"]), None);
    }

    #[test]
    fn phase_and_species_enthalpies_come_off_the_shipped_files() {
        let m = minteq();
        let co2 = m.phases["CO2(g)"].delta_h_kj.expect("CO2(g) delta_h");
        assert!((co2 - 4.06).abs() < 1e-9, "{co2}");
        let hco3 = m.species_delta_h_kj["HCO3-"];
        assert!((hco3 + 14.6).abs() < 1e-9, "{hco3}");
        // Water's dissociation is written with TWO products, `H2O = OH- +
        // H+`. The species being defined is the first of them.
        let oh = m.species_delta_h_kj["OH-"];
        assert!((oh - 55.81).abs() < 1e-9, "{oh}");

        // EVERY shipped database must yield species enthalpies, not just
        // the one this module's carbonate cycle happens to use. wateq4f
        // indents its equations where minteq.v4 does not, and keying on
        // indentation parsed it as an empty set — which is silent, because
        // every lookup then falls through to "master species, therefore
        // zero". A corpus proved for one source says nothing about another.
        for (tag, bytes) in [
            ("wateq4f", crate::databases::WATEQ4F),
            ("minteq.v4", crate::databases::minteq_v4()),
        ] {
            let parsed = DbIndex::parse(bytes);
            let nonzero = parsed
                .species_delta_h_kj
                .values()
                .filter(|v| **v != 0.0)
                .count();
            assert!(
                nonzero > 50,
                "{tag}: only {nonzero} non-zero species enthalpies — suspect the parser"
            );
            let oh = parsed
                .species_delta_h_kj
                .get("OH-")
                .unwrap_or_else(|| panic!("{tag} defines no hydroxide enthalpy"));
            assert!(*oh > 40.0 && *oh < 70.0, "{tag}: OH- at {oh} kJ/mol");
        }

        // pitzer states almost no `delta_h` at all — it gives log K as an
        // `-analytic` temperature expression instead — and the enthalpy is
        // recovered from the SLOPE of that expression. The value is pinned
        // against the engine's own answer, because a derivation nobody
        // checked against the thing it replaces is just arithmetic:
        // PHREEQC's `species_delta_h("OH-")` returns 56.36 for pitzer, and
        // `native_delta_h.rs` asserts the two agree at runtime.
        let pitzer = DbIndex::parse(crate::databases::PITZER);
        let oh = pitzer.species_delta_h_kj["OH-"];
        assert!(
            (oh - 56.36).abs() < 0.05,
            "pitzer hydroxide from the log K slope: {oh}"
        );

        // wateq4f writes kcal; the same field must come back in kJ.
        let w = DbIndex::parse(crate::databases::WATEQ4F);
        let co2 = w.phases["CO2(g)"].delta_h_kj.expect("CO2(g) delta_h");
        assert!((co2 - (-4.776 * 4.184)).abs() < 1e-6, "{co2}");

        // An entry that states no enthalpy must stay None rather than
        // becoming a confident zero. wateq4f has ~100 such phases; minteq.v4
        // states one for very nearly everything, which is itself the reason
        // the carbonate cycle above is derivable there and not here.
        assert!(
            w.phases
                .values()
                .any(|p| p.delta_h_kj.is_none() && p.log_k.is_some()),
            "no wateq4f phase lacks an enthalpy — suspect the parser, not the file"
        );
    }

    /// The Hess cycle in `derived::carbonate_acid_enthalpy_kj` depends on
    /// the SHAPE of these two rows, not only on their numbers. If a
    /// database update rewrites either, the algebra silently becomes a
    /// different reaction — so pin the shapes here and fail loudly.
    #[test]
    fn carbonate_rows_are_the_shape_the_algebra_assumes() {
        let text = String::from_utf8_lossy(crate::databases::minteq_v4());
        assert!(
            text.contains("H+ + CO3-2 = HCO3-"),
            "minteq.v4 no longer defines HCO3- by protonating the carbonate master species"
        );
        assert!(
            text.contains("CO2 + H2O = 2 H+ + CO3-2"),
            "minteq.v4's CO2(g) dissolution is no longer written to the carbonate master species"
        );
    }

    /// The seam the colligative relation rests on, pinned from this side.
    ///
    /// `kerotakis-core` decides whether to believe a reported water
    /// activity by testing `Provenance::model` against
    /// `states::ION_INTERACTION_MODEL_PREFIX`, because it sits below this
    /// crate and cannot ask which dataset answered. That is a string test,
    /// and a string test that nobody pins is a silent failure waiting: a
    /// reworded label would send every brine back to the ideal route and
    /// put one molal salt water back at −3.61 °C with nothing failing.
    ///
    /// So: the Pitzer description must start with it, and neither
    /// Debye–Hückel description may.
    /// The recipe and the English string are ONE sentence, not two.
    ///
    /// This is the property the whole split rests on, and here it is not a
    /// tidiness argument: `kerotakis_core::solve` routes the colligative
    /// answer on `Provenance.model.starts_with("Pitzer")`, so a recipe
    /// that rendered even one byte differently in English would silently
    /// send every brine back to the ideal route — the same failure the
    /// test below guards from the other side.
    #[test]
    fn the_recipe_renders_the_english_description_exactly() {
        for model in [
            ActivityModel::Pitzer,
            ActivityModel::WateqDebyeHuckel,
            ActivityModel::Davies,
        ] {
            assert_eq!(
                model.phrase().render(kerotakis_core::i18n::Locale::EN),
                model.describe(),
                "{model:?}"
            );
        }
    }

    /// The model NAMES are never translated, and the bound is.
    ///
    /// German gets the sentence and the decimal comma; *Davies* stays
    /// *Davies*, because it is a person.
    #[test]
    fn german_keeps_the_name_and_moves_the_decimal_point() {
        let de = kerotakis_core::i18n::Locale::parse("de");
        let davies = ActivityModel::Davies.phrase().render(de);
        assert!(davies.contains("Davies"), "{davies}");
        assert!(davies.contains("0,5"), "{davies}");
        assert!(!davies.contains("0.5"), "{davies}");
        assert!(!davies.contains("reliable to about"), "{davies}");
        let pitzer = ActivityModel::Pitzer.phrase().render(de);
        assert!(pitzer.contains("Pitzer"), "{pitzer}");
        assert!(!pitzer.contains("ionic strength"), "{pitzer}");
    }

    #[test]
    fn only_the_ion_interaction_model_carries_the_prefix_core_matches_on() {
        let prefix = kerotakis_core::states::ION_INTERACTION_MODEL_PREFIX;
        assert!(
            ActivityModel::Pitzer.describe().starts_with(prefix),
            "{}",
            ActivityModel::Pitzer.describe()
        );
        for other in [ActivityModel::WateqDebyeHuckel, ActivityModel::Davies] {
            assert!(
                !other.describe().starts_with(prefix),
                "{} must not be read as a solvent-activity model",
                other.describe()
            );
        }
        // And the dataset the router reaches for brine really is the one
        // with the model: `PITZER` is the block `parse` keys on.
        assert_eq!(
            DbIndex::parse(crate::databases::PITZER).activity_model,
            ActivityModel::Pitzer
        );
        for plain in [crate::databases::WATEQ4F, crate::databases::PHREEQC] {
            assert_ne!(DbIndex::parse(plain).activity_model, ActivityModel::Pitzer);
        }
    }

    #[test]
    fn redefining_species_drops_earlier_temperature_attributes() {
        for earlier in ["delta_h -72 kJ", "-analytical_expression 0 0 -1000 0 0"] {
            let source = format!("SOLUTION_SPECIES\nCu+2 + NH4+ = CuNH3+2 + H+\nlog_k -5.234\n{earlier}\nSOLUTION_SPECIES\nCu+2 + NH3 = CuNH3+2\nlog_k 4.0\nEND\n");
            let index = DbIndex::parse(source.as_bytes());
            assert!(!index.species_delta_h_kj.contains_key("CuNH3+2"));
        }
        let index = DbIndex::parse(crate::databases::minteq_v4());
        // minteq.v4's own row is on NH4+; the NBS row that replaces it, on NH3
        // with its own heat, is the one that must be read.
        let heat = index.species_delta_h_kj["CuNH3+2"];
        assert!((heat + 23.4).abs() < 1e-9, "{heat}");
    }
}
