use std::collections::BTreeMap;

use kerotakis_core::{
    material,
    species::{Colour, Phase as LegacyPhase, SpeciesData, REGISTRY},
    spectrum::BAND_NM,
    stoich::parse_formula,
};
use kerotakis_data::{
    Dimension, Method, NumericRecord, Phase, PhaseProperty, RegistryDocument, SourceLane,
    Uncertainty,
};
use kerotakis_registry_export::export_current_registry;

const IMPORT_METHOD: &str = "verbatim export from kerotakis_core::species::REGISTRY";

/// The seven dry solids the resistivity tranche covers, written out here
/// rather than read from the exporter's own table: a test that derives its
/// expectation from the code under test agrees with that code however
/// wrong it is. Silicon is deliberately absent - the registry has no
/// elemental silicon, and a semiconductor row would be a claim about
/// doping this bench cannot make.
const RESISTIVITY_KEYS: &[&str] = &["Ag", "Al", "Cu", "Fe", "Mg", "Zn", "graphite"];

/// The elements the exporter's `ATOMIC_WEIGHT_INTERVALS` table covers,
/// written out here rather than read from it, for the reason
/// `RESISTIVITY_KEYS` gives: a test that derives its expectation from the
/// code under test agrees with that code however wrong it is.
const ATOMIC_WEIGHT_ELEMENTS: &[&str] = &["C", "Cl", "H", "Na", "O"];

/// The five molar masses that lie outside the interval their own formula
/// implies, so the exporter declines to give them one.
///
/// Each is a finding rather than a tidying job, and
/// `docs/registry-uncertainty-and-measurement.md` says which kind: three are
/// values quoted more coarsely than their derivation supports, and two are
/// placeholder formulas standing in for proteins whose molar mass does not
/// come from a formula at all.
const MOLAR_MASS_OUTSIDE_ITS_OWN_DERIVATION: &[&str] =
    &["H2O2", "Na+", "O2", "amylase", "catalase", "casein"];

/// How many molar masses the five-element table actually reaches. Written
/// down so that widening the table, or changing a formula, moves a number a
/// reader can see rather than moving silently.
const MOLAR_MASSES_WITH_A_BAND: usize = 72;

/// Heats of solution of organic solids, each with the source it was read in.
const ORGANIC_DISSOLUTION: &[(&str, &str)] = &[
    ("ascorbic_acid", "literature/shalmashi-eliassi-2008"),
    ("sucrose", "literature/ict-5-1929-heats-of-solution"),
    ("glucose", "kerotakis/sugar-dissolution-enthalpies-v1"),
    ("fructose", "kerotakis/sugar-dissolution-enthalpies-v1"),
    (
        "malic_acid",
        "kerotakis/organic-acid-dissolution-enthalpies-v1",
    ),
    (
        "citric_acid",
        "kerotakis/organic-acid-dissolution-enthalpies-v1",
    ),
    (
        "tartaric_acid",
        "kerotakis/organic-acid-dissolution-enthalpies-v1",
    ),
];

/// Dissolution enthalpies computed from the NBS/Wagman 1982 tables.
const NBS_WAGMAN_DISSOLUTION: &[&str] = &[
    "KBr",
    "CuCl2",
    "Na3PO4",
    "Al2(SO4)3",
    // Missing-species lane (2026-11-24).
    "MgCl2",
    // Redox species (2026-11-25), ported from the species batch.
    "HNO3",
    "Br2",
    "CoCl2",
    "urea",
    // Generic-Cp lane (2026-11-25).
    "Co(NO3)2",
    "Ca(CH3COO)2",
    // Sweep fixes C (2026-12-02): neat-liquid dilution heat.
    "H2SO4",
    // Sweep D (2026-12-02): ammonium sulfate.
    "(NH4)2SO4",
];

fn reaches_the_atomic_weight_table(species: &SpeciesData) -> bool {
    let formula = parse_formula(species.formula).expect("formula parses");
    !formula.counts.is_empty()
        && formula
            .counts
            .keys()
            .all(|element| ATOMIC_WEIGHT_ELEMENTS.contains(&element.as_str()))
}

#[test]
fn checked_in_source_document_is_current_byte_for_byte() {
    let mut generated =
        serde_json::to_string_pretty(&export_current_registry().expect("export current registry"))
            .expect("serialize current registry");
    generated.push('\n');
    let checked_in = include_str!("../../../data/registry/registry-source-v1.json");
    if generated != checked_in {
        // A line number alone sends the reader to a file they cannot
        // regenerate without running the exporter. Print the first few
        // disagreements as a pair, so the difference itself is in the log.
        let differences: Vec<String> = generated
            .lines()
            .zip(checked_in.lines())
            .enumerate()
            .filter(|(_, (current, committed))| current != committed)
            .take(5)
            .map(|(index, (current, committed))| {
                format!(
                    "  line {}:\n    exporter:  {current}\n    checked in: {committed}",
                    index + 1
                )
            })
            .collect();
        let counts = format!(
            "exporter wrote {} lines, the checked-in file has {}",
            generated.lines().count(),
            checked_in.lines().count()
        );
        let body = if differences.is_empty() {
            format!("{counts}; one file is a prefix of the other")
        } else {
            format!("{counts}\n{}", differences.join("\n"))
        };
        panic!(
            "checked-in source registry differs; regenerate with \
             `cargo run -p kerotakis-registry-export -- \
             data/registry/registry-source-v1.json`\n{body}"
        );
    }
}

#[test]
fn every_legacy_field_is_present_and_unchanged() {
    let document = export_current_registry().expect("export current registry");
    document.validate().expect("export validates");

    assert_eq!(
        document
            .sources
            .iter()
            .filter(|source| source.id.starts_with("legacy/"))
            .count(),
        REGISTRY
            .iter()
            .filter(|species| {
                !matches!(
                    species.key,
                    "isopropanol"
                        | "sucrose"
                        | "Fe2O3"
                        | "epsomite"
                        | "chalcanthite"
                        | "SiO2"
                        | "Cu2O"
                        | "Na2S"
                        | "HS-"
                        | "S-2"
                        | "H2S(aq)"
                        | "H+"
                        | "CO2(aq)"
                        | "CO3-2"
                        | "HPO4-2"
                        | "PO4-3"
                        | "NO2-"
                        | "ClO3-"
                        | "ClO4-"
                        | "IO3-"
                        | "KSCN"
                        | "SCN-"
                        | "tartaric_acid"
                        | "(NH4)2CO3"
                        | "lactose"
                        | "casein"
                        | "luminol"
                        | "H4SiO4"
                        | "HF"
                )
            })
            .count()
    );
    assert_eq!(document.material_recipes.len(), material::all().len());
    let lugol = document
        .material_recipe("Lugol-Lösung_1%", Some("de"))
        .expect("localized dilute Lugol recipe");
    assert_eq!(lugol.canonical_key, "lugol_solution_1_percent");
    assert_eq!(lugol.components.len(), 3);
    assert!(lugol.unresolved_fraction.is_none());
    assert_eq!(document.identities.len(), REGISTRY.len());
    assert_eq!(document.compositions.len(), REGISTRY.len());
    // EXP-33: three mandatory records per species, plus the optional
    // dissolution enthalpy, plus one record per curated transition
    // temperature the species carries.
    let transition_records: usize = REGISTRY
        .iter()
        .filter_map(|species| species.transitions)
        .map(|t| {
            [
                t.melting_k,
                t.boiling_k,
                t.sublimation_k,
                t.decomposition_k,
                t.dehydration_k,
            ]
            .iter()
            .filter(|v| v.is_some())
            .count()
        })
        .sum();
    assert!(
        transition_records > 0,
        "the transition tranche must survive the round trip"
    );
    // ...plus the solvent's two latent heats, which became registry records
    // on 2026-09-15. They are counted by name rather than by a field on
    // `SpeciesData`, because there is no such field: `states.rs` used to own
    // both as Rust constants and now generates them from these records
    // instead. If the tranche ever grows past water, this literal is the
    // thing that has to be argued rather than bumped.
    const LATENT_HEAT_RECORDS: usize = 2;
    assert_eq!(
        document.phase_thermodynamics.len(),
        REGISTRY.len() * 3
            + REGISTRY
                .iter()
                .filter(|species| species.dissolution_enthalpy_kj.is_some())
                .count()
            + transition_records
            + RESISTIVITY_KEYS.len()
            + LATENT_HEAT_RECORDS
    );
    let latent: Vec<&str> = document
        .phase_thermodynamics
        .iter()
        .filter(|record| {
            matches!(
                record.property,
                PhaseProperty::EnthalpyOfFusion | PhaseProperty::EnthalpyOfVaporisation
            )
        })
        .map(|record| record.id.as_str())
        .collect();
    assert_eq!(
        latent,
        vec!["enthalpy-of-fusion/water", "enthalpy-of-vaporisation/water"],
        "the latent-heat tranche is water and only water: `phase_route`'s \
         FUSION_ENTHALPIES owns every other substance's fusion, and two \
         solvers moving the same ice would be the bug its doc comment warns \
         about"
    );
    // The resistivity tranche is one source record, cited by every
    // resistivity value and by nothing else, and it reaches exactly the
    // seven species named above.
    let resistivity = document
        .sources
        .iter()
        .filter(|source| source.id == "kerotakis/electrical-resistivity-v1")
        .collect::<Vec<_>>();
    assert_eq!(resistivity.len(), 1);
    assert_eq!(resistivity[0].lane, SourceLane::Runtime);
    assert!(
        resistivity[0].citation.contains("PENDING REVIEW"),
        "the resistivity tranche's lane is not cleared and its citation must say so"
    );
    let mut cited: Vec<&str> = document
        .phase_thermodynamics
        .iter()
        .filter(|record| record.quantity.source_id == "kerotakis/electrical-resistivity-v1")
        .map(|record| record.species_id.as_str())
        .collect();
    cited.sort_unstable();
    assert_eq!(cited, RESISTIVITY_KEYS);
    assert_eq!(
        REGISTRY
            .iter()
            .filter(|species| species.electrical_resistivity.is_some())
            .count(),
        RESISTIVITY_KEYS.len(),
        "every exported resistivity must come back into REGISTRY"
    );
    // The withdrawn editorial tranche is gone (2026-11-11): every
    // transition value cites its own reviewed per-species source, and no
    // record may still point at `kerotakis/phase-transitions-v1`.
    assert!(!document
        .sources
        .iter()
        .any(|source| source.id == "kerotakis/phase-transitions-v1"));
    for record in &document.phase_thermodynamics {
        if record.id.contains("-point/") {
            assert!(
                record
                    .quantity
                    .source_id
                    .starts_with("literature/transition-points/"),
                "{} cites {}",
                record.id,
                record.quantity.source_id
            );
            assert!(
                document
                    .sources
                    .iter()
                    .any(|source| source.id == record.quantity.source_id),
                "{} cites a source that was not exported",
                record.id
            );
        }
    }
    // Legacy dissolution values retain their own tranche. The independently
    // reviewed anhydrous carbonate reference has a separate source below.
    let dissolution = document
        .sources
        .iter()
        .filter(|source| source.id == "kerotakis/dissolution-enthalpies-v1")
        .collect::<Vec<_>>();
    assert_eq!(dissolution.len(), 1);
    assert_eq!(dissolution[0].lane, SourceLane::Runtime);
    assert_eq!(dissolution[0].licence, "CC-BY-4.0");
    assert_eq!(
        document
            .phase_thermodynamics
            .iter()
            .filter(|record| record.quantity.source_id == "kerotakis/dissolution-enthalpies-v1")
            .count(),
        REGISTRY
            .iter()
            .filter(|species| species.dissolution_enthalpy_kj.is_some()
                && !matches!(
                    species.key,
                    // Their own reviewed sources: Berg & Vanderzee, and the
                    // NBS/Wagman 1982 soluble-salt rows (A2, 2026-11-21).
                    "Na2CO3" | "KBr" | "CuCl2" | "Na3PO4" | "Al2(SO4)3"
                        // Missing-species lane (2026-11-24), NBS/Wagman 1982.
                        | "MgCl2" | "CoCl2" | "urea"
                        // Generic-Cp lane (2026-11-25), NBS/Wagman 1982.
                        | "Co(NO3)2" | "Ca(CH3COO)2"
                        // Redox species (2026-11-25), ported NBS/Wagman 1982 rows.
                        | "HNO3" | "Br2"
                        // Sweep fixes C (2026-12-02), NBS/Wagman 1982.
                        | "H2SO4"
                        // Sweep D (2026-12-02), NBS/Wagman 1982.
                        | "(NH4)2SO4"
                        // Solutions (2026-12-24): Wagman, Goldberg & Tewari, Apelblat,
                        // the 1929 tables and the slope of a measured curve.
                        | "ascorbic_acid"
                        | "sucrose"
                        | "glucose"
                        | "fructose"
                        | "malic_acid"
                        | "citric_acid"
                        | "tartaric_acid"
                ))
            .count()
    );
    assert_eq!(
        document.optical.len(),
        REGISTRY
            .iter()
            .filter(|species| has_optical(species))
            .count()
    );
    assert_eq!(
        document.model_parameters.len(),
        REGISTRY.len()
            // Fourteen source-authored analytical identities (the aqueous basis,
            // now including the HS-, S-2 and H2S(aq) sulfide split, and
            // chlorate, perchlorate and iodate) have no dissolution
            // observation. Export must not turn an absent parameter into a
            // fictitious legacy measurement of zero.
            - 14
            + REGISTRY
                .iter()
                .filter(|species| species.colour.is_some())
                .count()
            + REGISTRY
                .iter()
                .filter(|species| species.forms_only_above_k.is_some())
                .count()
            + REGISTRY
                .iter()
                .filter(|species| species.aqueous_solubility_g_per_100_ml.is_some())
                .count()
            // KID-7: a solute with a reviewed 100 °C point exports a second
            // solubility record beside its 20 °C one.
            + REGISTRY
                .iter()
                .filter(|species| species.aqueous_solubility_g_per_100_ml_at_100c.is_some())
                .count()
            + REGISTRY.iter().filter(|species| species.magnetic).count()
    );
    assert!(document.transport.is_empty());
    assert!(document.safety.is_empty());
    assert!(document.microstates.is_empty());

    for species in REGISTRY {
        compare_species(&document, species);
    }
}

fn compare_species(document: &RegistryDocument, species: &SpeciesData) {
    if matches!(
        species.key,
        "H+" | "CO2(aq)"
            | "CO3-2"
            | "HPO4-2"
            | "PO4-3"
            | "NO2-"
            | "ClO3-"
            | "ClO4-"
            | "IO3-"
            | "KSCN"
            | "SCN-"
            | "HS-"
            | "S-2"
            | "H2S(aq)"
            | "H4SiO4"
            | "HF"
    ) {
        let reviewed_in = match species.key {
            "H4SiO4" => "kerotakis/silicic-acid-v1",
            "HF" => "kerotakis/hydrofluoric-acid-v1",
            _ => "kerotakis/aqueous-basis-v1",
        };
        let identity = document
            .identities
            .iter()
            .find(|r| r.id == species.key)
            .unwrap();
        assert_eq!(identity.name, species.name);
        assert_eq!(identity.evidence.source_id, reviewed_in);
        let composition = document
            .compositions
            .iter()
            .find(|r| r.species_id == species.key)
            .unwrap();
        assert_eq!(composition.formula, species.formula);
        for (property, value) in [
            (PhaseProperty::MolarMass, species.molar_mass),
            (PhaseProperty::MolarHeatCapacity, species.heat_capacity),
            (PhaseProperty::MassDensity, species.density),
        ] {
            let row = document
                .phase_thermodynamics
                .iter()
                .find(|r| r.species_id == species.key && r.property == property)
                .unwrap();
            assert_eq!(row.quantity.value, value);
            assert_eq!(row.quantity.source_id, reviewed_in);
            assert!(matches!(
                row.quantity.method,
                Method::Derived(_) | Method::Curated(_)
            ));
        }
        return;
    }
    let source_id = match species.key {
        "isopropanol" => "us-federal/isopropanol-chris".to_string(),
        "sucrose" => "kerotakis/sucrose-teaching-properties-v1".to_string(),
        "Fe2O3" => "us-federal/nasa-cea-hematite".to_string(),
        "epsomite" => "us-federal/usgs-epsomite".to_string(),
        "chalcanthite" => "us-federal/usgs-chalcanthite".to_string(),
        "SiO2" => "us-federal/pubchem-silica".to_string(),
        "Cu2O" => "kerotakis/cu2o-reviewed-properties-v1".to_string(),
        "Na2S" => "kerotakis/na2s-reviewed-properties-v1".to_string(),
        "tartaric_acid" => "kerotakis/t5-tartaric-acid-teaching-v1".to_string(),
        "(NH4)2CO3" => "kerotakis/t5-ammonium-carbonate-teaching-v1".to_string(),
        "lactose" => "kerotakis/t5-lactose-teaching-v1".to_string(),
        "casein" => "kerotakis/t5-casein-teaching-v1".to_string(),
        "luminol" => "kerotakis/t5-luminol-teaching-v1".to_string(),
        _ => format!("legacy/{}", species.key),
    };
    let source = document
        .sources
        .iter()
        .find(|record| record.id == source_id)
        .unwrap_or_else(|| panic!("missing source for {}", species.key));
    assert_eq!(
        source.citation, species.provenance,
        "{} provenance",
        species.key
    );
    if species.key == "isopropanol" {
        assert_eq!(source.lane, SourceLane::Runtime);
        assert_eq!(source.licence, "LicenseRef-US-Public-Domain");
        assert_eq!(
            source.origin.as_deref(),
            Some("https://pubchem.ncbi.nlm.nih.gov/compound/3776")
        );
    } else if species.key == "sucrose" {
        assert_eq!(source.lane, SourceLane::Runtime);
        assert_eq!(source.licence, "CC-BY-4.0");
        assert_eq!(
            source.origin.as_deref(),
            Some("crates/kerotakis-registry-export/src/lib.rs")
        );
    } else if species.key == "Fe2O3" {
        assert_eq!(source.lane, SourceLane::Runtime);
        assert_eq!(source.licence, "LicenseRef-US-Public-Domain");
        assert_eq!(source.origin.as_deref(), Some("vendor/nasa-cea/thermo.inp"));
    } else if matches!(species.key, "epsomite" | "chalcanthite") {
        // Both hydrates come from the same USGS database and therefore
        // share a provenance shape; asserting them together says so.
        assert_eq!(source.lane, SourceLane::Runtime);
        assert_eq!(source.licence, "LicenseRef-US-Public-Domain");
        assert_eq!(
            source.origin.as_deref(),
            Some("vendor/iphreeqc/database/wateq4f.dat")
        );
    } else if species.key == "Cu2O" {
        assert_eq!(source.lane, SourceLane::Runtime);
        assert_eq!(source.licence, "CC-BY-4.0");
        assert_eq!(
            source.origin.as_deref(),
            Some("data/registry/registry-source-v1.json")
        );
        assert_eq!(source.retrieved.as_deref(), Some("2026-11-14"));
    } else if species.key == "Na2S" {
        assert_eq!(source.lane, SourceLane::Runtime);
        assert_eq!(source.licence, "CC-BY-4.0");
        assert_eq!(
            source.origin.as_deref(),
            Some("data/registry/registry-source-v1.json")
        );
        assert_eq!(
            source.revision.as_deref(),
            Some("Na2S reviewed properties v1")
        );
        assert_eq!(source.retrieved.as_deref(), Some("2026-11-19"));
    } else if species.key == "SiO2" {
        assert_eq!(source.lane, SourceLane::Runtime);
        assert_eq!(source.licence, "LicenseRef-US-Public-Domain");
        assert_eq!(
            source.origin.as_deref(),
            Some("https://pubchem.ncbi.nlm.nih.gov/compound/24261")
        );
    } else if matches!(
        species.key,
        "tartaric_acid" | "(NH4)2CO3" | "lactose" | "casein" | "luminol"
    ) {
        assert_eq!(source.lane, SourceLane::Runtime);
        assert_eq!(source.licence, "CC-BY-4.0");
        assert_eq!(
            source.origin.as_deref(),
            Some("data/registry/registry-source-v1.json")
        );
        assert_eq!(source.revision.as_deref(), Some("T5 v1"));
        assert_eq!(source.retrieved.as_deref(), Some("2026-12-18"));
    } else {
        assert_eq!(source.lane, SourceLane::BuildOracle, "{} lane", species.key);
        assert_eq!(
            source.licence, "LicenseRef-Kerotakis-Legacy-Provenance-Review-Required",
            "{} licence boundary",
            species.key
        );
        assert_eq!(
            source.origin.as_deref(),
            Some("crates/kerotakis-core/src/species.rs")
        );
        assert_eq!(source.revision, None);
        assert_eq!(source.retrieved, None);
    }

    let identity = document
        .identities
        .iter()
        .find(|record| record.id == species.key)
        .unwrap_or_else(|| panic!("missing identity for {}", species.key));
    assert_eq!(identity.name, species.name, "{} name", species.key);
    assert_eq!(
        identity.canonical_key,
        if species.inchikey.is_empty() {
            format!("legacy:species/{}", species.key)
        } else {
            species.inchikey.to_string()
        },
        "{} canonical key",
        species.key
    );
    let expected_identifiers = if species.inchikey.is_empty() {
        BTreeMap::new()
    } else {
        BTreeMap::from([("inchikey".to_string(), species.inchikey.to_string())])
    };
    assert_eq!(
        identity.identifiers, expected_identifiers,
        "{} identifiers",
        species.key
    );
    assert!(identity.synonyms.is_empty());
    assert_imported_evidence(
        &identity.evidence.source_id,
        &identity.evidence.method,
        &source_id,
    );

    let composition = document
        .compositions
        .iter()
        .find(|record| record.species_id == species.key)
        .unwrap_or_else(|| panic!("missing composition for {}", species.key));
    assert_eq!(
        composition.formula, species.formula,
        "{} formula",
        species.key
    );
    let parsed = parse_formula(species.formula).expect("legacy formula remains parseable");
    let exported_counts: BTreeMap<_, _> = composition
        .elements
        .iter()
        .map(|element| (element.element.clone(), element.count.value))
        .collect();
    assert_eq!(exported_counts, parsed.counts, "{} elements", species.key);
    assert_eq!(
        composition.net_charge.value, parsed.charge,
        "{} charge",
        species.key
    );
    assert_imported_evidence(
        &composition.evidence.source_id,
        &composition.evidence.method,
        &source_id,
    );

    let phase = phase(species.standard_phase);
    assert_property(
        document,
        species,
        PhaseProperty::MolarMass,
        species.molar_mass,
        "g/mol",
        Dimension::MolarMass,
        phase,
        &source_id,
    );
    assert_property(
        document,
        species,
        PhaseProperty::MolarHeatCapacity,
        species.heat_capacity,
        "J/(mol.K)",
        Dimension::MolarHeatCapacity,
        phase,
        &source_id,
    );
    if species.key == "NH3" {
        // 2026-11-11: the 28 % aqueous ammonia density is a reviewed row
        // (International Critical Tables vol. 3), not the legacy import.
        let record = document
            .phase_thermodynamics
            .iter()
            .find(|record| {
                record.species_id == "NH3" && record.property == PhaseProperty::MassDensity
            })
            .expect("NH3 density");
        assert_eq!(record.quantity.value, species.density);
        assert_eq!(
            record.quantity.source_id,
            "literature/ict-vol3-aqueous-ammonia-density"
        );
    } else {
        assert_property(
            document,
            species,
            PhaseProperty::MassDensity,
            species.density,
            "g/mL",
            Dimension::MassDensity,
            phase,
            &source_id,
        );
    }
    // EXP-33's pattern, applied to a second claim. An enthalpy of dissolution
    // does not come from the same place a molar mass does — for three of the
    // seventeen the species citation did not mention it at all — so it rides
    // its own source record and carries a per-row note stating the arithmetic
    // a reviewer can check. Asserting all three here is what stops the record
    // quietly reverting to the species citation the next time this file is
    // regenerated.
    match species.dissolution_enthalpy_kj {
        Some(value) => {
            let record = document
                .phase_thermodynamics
                .iter()
                .find(|record| {
                    record.species_id == species.key
                        && record.property == PhaseProperty::EnthalpyOfDissolution
                })
                .unwrap_or_else(|| panic!("missing dissolution enthalpy for {}", species.key));
            assert_eq!(record.phase, phase, "{} dissolution phase", species.key);
            assert_eq!(
                record.quantity.value, value,
                "{} dissolution value",
                species.key
            );
            assert_eq!(record.quantity.unit.symbol, "kJ/mol");
            assert_eq!(record.quantity.unit.dimension, Dimension::MolarEnergy);
            assert_eq!(record.quantity.conditions.phase, Some(phase));
            if species.key == "Na2CO3" {
                assert_eq!(value, -26.656);
                assert_eq!(
                    record.quantity.uncertainty,
                    Uncertainty::Absolute { plus_minus: 0.126 }
                );
                assert_eq!(
                    record.quantity.source_id,
                    "literature/berg-vanderzee-anhydrous-carbonate-dissolution"
                );
                let temperature = record
                    .quantity
                    .conditions
                    .temperature
                    .as_ref()
                    .expect("reviewed dissolution reference temperature");
                assert_eq!(temperature.lower, 298.15);
                assert_eq!(temperature.upper, 298.15);
                assert_eq!(temperature.unit.symbol, "K");
                assert_eq!(temperature.unit.dimension, Dimension::Temperature);
                assert_eq!(
                    record.quantity.conditions.medium.as_deref(),
                    Some("water, infinite-dilution standard state")
                );
                assert!(record
                    .quantity
                    .conditions
                    .notes
                    .as_deref()
                    .unwrap()
                    .contains("Anhydrous"));
                let sources: Vec<_> = document
                    .sources
                    .iter()
                    .filter(|source| source.id == record.quantity.source_id)
                    .collect();
                assert_eq!(
                    sources.len(),
                    1,
                    "one reviewed source, no duplicate legacy alias"
                );
                assert_eq!(sources[0].lane, SourceLane::Runtime);
                assert_eq!(sources[0].licence, "CC0-1.0");
                assert!(sources[0]
                    .citation
                    .contains("primary paper was not directly accessible"));
            } else if let Some((_, source_id)) = ORGANIC_DISSOLUTION
                .iter()
                .find(|(key, _)| *key == species.key)
            {
                assert_eq!(record.quantity.source_id, *source_id, "{}", species.key);
                let temperature = record.quantity.conditions.temperature.as_ref().unwrap();
                assert_eq!((temperature.lower, temperature.upper), (298.15, 298.15));
                let sources: Vec<_> = document
                    .sources
                    .iter()
                    .filter(|source| source.id == *source_id)
                    .collect();
                assert_eq!(sources.len(), 1, "one reviewed source");
                assert_eq!(sources[0].lane, SourceLane::Runtime);
            } else if NBS_WAGMAN_DISSOLUTION.contains(&species.key) {
                // NBS/Wagman 1982 formation-enthalpy differences: the soluble
                // salt class (#900). Each row states
                // its 298.15 K standard state and its arithmetic, and cites
                // the one reviewed public-domain source.
                assert_eq!(
                    record.quantity.source_id, "literature/nbs-wagman-1982-dissolution",
                    "{} dissolution enthalpy must cite NBS/Wagman 1982",
                    species.key
                );
                assert_eq!(record.quantity.uncertainty, Uncertainty::Unestablished);
                let temperature = record
                    .quantity
                    .conditions
                    .temperature
                    .as_ref()
                    .expect("reviewed dissolution reference temperature");
                assert_eq!(temperature.lower, 298.15);
                assert_eq!(temperature.upper, 298.15);
                assert!(record
                    .quantity
                    .conditions
                    .notes
                    .as_deref()
                    .is_some_and(|notes| notes.contains("Table") && notes.contains("dfH")));
                let sources: Vec<_> = document
                    .sources
                    .iter()
                    .filter(|source| source.id == record.quantity.source_id)
                    .collect();
                assert_eq!(sources.len(), 1, "one reviewed source");
                assert_eq!(sources[0].licence, "LicenseRef-US-Public-Domain");
            } else {
                assert_eq!(record.quantity.uncertainty, Uncertainty::Unestablished);
                assert_eq!(
                    record.quantity.source_id, "kerotakis/dissolution-enthalpies-v1",
                    "{} dissolution enthalpy must cite its own tranche",
                    species.key
                );
            }
            assert!(
                matches!(record.quantity.method, Method::Curated(_)),
                "{} dissolution enthalpy is curated, not imported",
                species.key
            );
            assert!(
                record
                    .quantity
                    .conditions
                    .notes
                    .as_deref()
                    .is_some_and(|note| !note.trim().is_empty()),
                "{} dissolution enthalpy has no per-row provenance note",
                species.key
            );
        }
        None => assert!(document.phase_thermodynamics.iter().all(|record| {
            record.species_id != species.key
                || record.property != PhaseProperty::EnthalpyOfDissolution
        })),
    }

    // Same shape as the dissolution block above, for the same reason: a
    // resistivity is a different claim from a molar mass, and asserting
    // its source here is what stops the record quietly reverting to the
    // species citation the next time this file is regenerated.
    match species.electrical_resistivity {
        Some(resistivity) => {
            let record = document
                .phase_thermodynamics
                .iter()
                .find(|record| {
                    record.species_id == species.key
                        && record.property
                            == PhaseProperty::Other("electrical_resistivity".to_string())
                })
                .unwrap_or_else(|| panic!("missing resistivity for {}", species.key));
            assert_eq!(
                record.phase, phase,
                "{} resistivity is a dry-solid claim",
                species.key
            );
            assert_eq!(
                record.quantity.value, resistivity.ohm_m,
                "{} resistivity value",
                species.key
            );
            assert_eq!(record.quantity.unit.symbol, "Ohm.m");
            assert_eq!(
                record.quantity.unit.dimension,
                Dimension::Other("electrical_resistivity".to_string())
            );
            assert_eq!(record.quantity.uncertainty, Uncertainty::Unestablished);
            assert_eq!(
                record.quantity.source_id, "kerotakis/electrical-resistivity-v1",
                "{} resistivity must cite its own tranche",
                species.key
            );
            assert!(
                matches!(record.quantity.method, Method::Curated(_)),
                "{} resistivity is curated, not imported",
                species.key
            );
            assert_eq!(
                record.quantity.conditions.notes.as_deref(),
                resistivity.boundary,
                "{} resistivity boundary must survive the round trip",
                species.key
            );
            let temperature = record
                .quantity
                .conditions
                .temperature
                .as_ref()
                .unwrap_or_else(|| panic!("{} resistivity states no temperature", species.key));
            assert_eq!(temperature.lower, 293.15);
            assert_eq!(temperature.upper, 293.15);
        }
        None => assert!(document.phase_thermodynamics.iter().all(|record| {
            record.species_id != species.key
                || record.property != PhaseProperty::Other("electrical_resistivity".to_string())
        })),
    }

    compare_optical(document, species, phase, &source_id);
    compare_model_parameters(document, species, phase, &source_id);
}

// Each argument names one column of the exported property record; bundling
// them would make the table-like call sites less explicit.
#[allow(clippy::too_many_arguments)]
fn assert_property(
    document: &RegistryDocument,
    species: &SpeciesData,
    property: PhaseProperty,
    value: f64,
    symbol: &str,
    dimension: Dimension,
    phase: Phase,
    source_id: &str,
) {
    let record = document
        .phase_thermodynamics
        .iter()
        .find(|record| record.species_id == species.key && record.property == property)
        .unwrap_or_else(|| panic!("missing {property:?} for {}", species.key));
    assert_eq!(record.phase, phase, "{} {property:?} phase", species.key);
    if property == PhaseProperty::MolarMass {
        // A molar mass no longer carries the blanket import stamp where the
        // atomic-weight table reaches it, so the generic imported-quantity
        // shape below does not describe it. What every molar mass must
        // still satisfy is here; the reach itself is asserted separately,
        // against a hand-written expectation.
        assert_eq!(record.quantity.value, value, "{} molar mass", species.key);
        match &record.quantity.uncertainty {
            Uncertainty::Interval { lower, upper } => {
                assert!(
                    lower <= &value && &value <= upper,
                    "{} molar mass {value} outside its own band [{lower}, {upper}]",
                    species.key
                );
                assert!(
                    matches!(record.quantity.method, Method::Derived(_)),
                    "{} carries a propagated interval, so its method must say \
                     what derived it",
                    species.key
                );
                assert!(
                    reaches_the_atomic_weight_table(species)
                        && !MOLAR_MASS_OUTSIDE_ITS_OWN_DERIVATION.contains(&species.key),
                    "{} carries a band the atomic-weight table cannot have \
                     produced",
                    species.key
                );
            }
            Uncertainty::Unestablished => assert!(
                !reaches_the_atomic_weight_table(species)
                    || MOLAR_MASS_OUTSIDE_ITS_OWN_DERIVATION.contains(&species.key),
                "{} is reachable by the atomic-weight table and is not a \
                 declared finding, so it must carry a band",
                species.key
            ),
            other => panic!("{} molar mass has uncertainty {other:?}", species.key),
        }
        // The hydroxide mass is the one molar mass with a reviewed
        // derivation of its own - "registry water mass minus hydrogen mass"
        // - and the interval pass must add a band to it WITHOUT trading that
        // specific account for its own general one.
        if species.key == "OH-" {
            assert_eq!(record.quantity.value, 17.007);
            assert_eq!(record.quantity.source_id, "kerotakis/aqueous-basis-v1");
            let Method::Derived(detail) = &record.quantity.method else {
                panic!("the hydroxide mass must stay derived");
            };
            assert!(
                detail.contains("hydroxide"),
                "the hydroxide mass lost its own derivation to the general \
                 atomic-weight one: {detail}"
            );
        }
        return;
    }
    assert_imported_quantity(&record.quantity, value, symbol, dimension, phase, source_id);
}

fn compare_optical(
    document: &RegistryDocument,
    species: &SpeciesData,
    phase: Phase,
    source_id: &str,
) {
    let record = document
        .optical
        .iter()
        .find(|record| record.species_id == species.key);
    if !has_optical(species) {
        assert!(
            record.is_none(),
            "unexpected optical record for {}",
            species.key
        );
        return;
    }
    let record = record.unwrap();
    assert_eq!(record.phase, phase);
    assert_eq!(record.appearance.as_deref(), species.appearance);
    assert_eq!(record.flame_colour.as_deref(), species.flame_colour);
    assert_eq!(record.reflective_srgb, species.colour.map(rgb_hex));
    assert_imported_evidence(
        &record.evidence.source_id,
        &record.evidence.method,
        source_id,
    );
    match species.spectrum {
        Some(bands) => {
            let values = *bands;
            assert_eq!(record.spectrum.len(), BAND_NM.len());
            // 2026-12-23: copper's bands are a measured standard solution's.
            if species.key == "Cu+2" {
                for ((sample, wavelength), value) in record.spectrum.iter().zip(BAND_NM).zip(values)
                {
                    assert_eq!(sample.wavelength.value, wavelength);
                    assert_eq!(sample.molar_absorptivity.value, value);
                    let source = &sample.molar_absorptivity.source_id;
                    assert_eq!(source, "literature/nbs-lc1017-copper");
                    assert!(document.sources.iter().any(|known| known.id == *source));
                }
                return;
            }
            for ((sample, wavelength), value) in record.spectrum.iter().zip(BAND_NM).zip(values) {
                assert_imported_quantity(
                    &sample.wavelength,
                    wavelength,
                    "nm",
                    Dimension::Wavelength,
                    phase,
                    source_id,
                );
                assert_imported_quantity(
                    &sample.molar_absorptivity,
                    value,
                    "L/(mol.cm)",
                    Dimension::MolarAbsorptivity,
                    phase,
                    source_id,
                );
            }
        }
        None => assert!(record.spectrum.is_empty()),
    }
}

fn compare_model_parameters(
    document: &RegistryDocument,
    species: &SpeciesData,
    phase: Phase,
    source_id: &str,
) {
    let dissolves = parameter(
        document,
        &format!("dissolves-without-speciation/{}", species.key),
    );
    assert_eq!(
        dissolves.quantity.value,
        if species.dissolves_without_speciation {
            1.0
        } else {
            0.0
        }
    );
    assert_eq!(dissolves.quantity.uncertainty, Uncertainty::Exact);
    if species.key == "I2" {
        assert_eq!(
            dissolves.quantity.source_id,
            "literature/hartley-campbell-iodine-water"
        );
        assert!(matches!(dissolves.quantity.method, Method::Curated(_)));
    } else {
        assert_eq!(dissolves.quantity.source_id, source_id);
    }

    match species.aqueous_solubility_g_per_100_ml {
        Some(value) => {
            let solubility = parameter(document, &format!("aqueous-solubility/{}", species.key));
            match reviewed_solubility(species.key) {
                Some(reviewed) => assert_reviewed_solubility(
                    &solubility.quantity,
                    value,
                    phase,
                    &reviewed,
                    reviewed.cold_k,
                ),
                None => assert_imported_quantity(
                    &solubility.quantity,
                    value,
                    "g/100mL",
                    Dimension::MassConcentration,
                    phase,
                    source_id,
                ),
            }
        }
        None => assert_missing_parameter(document, &format!("aqueous-solubility/{}", species.key)),
    }
    // The 100 °C point of a reviewed solubility is the same paper's other
    // row, and it has to carry the same claim. A hot point that quietly
    // regressed to `imported` would say the registry had read a second
    // number out of a table, which is the thing this file is here to catch.
    if let (Some(hot), Some(reviewed)) = (
        species.aqueous_solubility_g_per_100_ml_at_100c,
        reviewed_solubility(species.key),
    ) {
        let record = parameter(
            document,
            &format!("aqueous-solubility-100c/{}", species.key),
        );
        assert_reviewed_solubility(&record.quantity, hot, phase, &reviewed, 373.15);
    }
    match species.colour {
        Some(colour) => {
            let tint = parameter(document, &format!("legacy-tint-strength/{}", species.key));
            assert_imported_quantity(
                &tint.quantity,
                colour.strength,
                "L/(mol.cm)",
                Dimension::MolarAbsorptivity,
                phase,
                source_id,
            );
        }
        None => {
            assert_missing_parameter(document, &format!("legacy-tint-strength/{}", species.key))
        }
    }
    match species.forms_only_above_k {
        Some(temperature) => {
            let threshold = parameter(document, &format!("forms-only-above/{}", species.key));
            assert_imported_quantity(
                &threshold.quantity,
                temperature,
                "K",
                Dimension::Temperature,
                phase,
                source_id,
            );
        }
        None => assert_missing_parameter(document, &format!("forms-only-above/{}", species.key)),
    }
    if species.magnetic {
        let magnetic = parameter(document, &format!("magnetic/{}", species.key));
        assert_eq!(magnetic.quantity.value, 1.0);
        assert_eq!(magnetic.quantity.unit.symbol, "1");
        assert_eq!(magnetic.quantity.unit.dimension, Dimension::Dimensionless);
        assert_eq!(magnetic.quantity.uncertainty, Uncertainty::Exact);
        assert_eq!(magnetic.quantity.source_id, source_id);
    } else {
        assert_missing_parameter(document, &format!("magnetic/{}", species.key));
    }
}

/// A solubility whose source is the paper that MADE the measurement rather
/// than the legacy table, and the temperature the cold point was measured
/// at.
///
/// Written out here rather than read from the exporter, for the reason
/// `RESISTIVITY_KEYS` gives: a test that derives its expectation from the
/// code under test agrees with that code however wrong it is. The
/// temperature is in the table because it is the field most likely to be
/// got wrong quietly — two of these are 18 °C rows read at this bench's
/// 20 °C anchor, because the paper prints no 25 °C figure for them, and a
/// regeneration that rounded that away would be losing the only warning a
/// reader gets.
struct ReviewedSolubility {
    source: &'static str,
    cold_k: f64,
    /// `false` where the shipped number is arithmetic on top of the cited
    /// experiment rather than the experiment's own figure — brucite, whose
    /// source publishes a solubility PRODUCT. That record must claim
    /// `derived`, and a regeneration that promoted it to `measured` would
    /// be claiming somebody weighed a number nobody weighed.
    measured: bool,
}

const MELCHER_1910: &str = "literature/melcher-barium-sulphate-1910";
const ALMKVIST_1918: &str = "literature/almkvist-metal-hydroxide-solubility-1918";
const PECHET_1940: &str = "literature/pechet-cupric-oxide-solubility-1940";
const MCGEE_1977: &str = "literature/mcgee-hostetler-brucite-1977";
const BATES_1956: &str = "literature/bates-bower-smith-calcium-hydroxide-1956";
const BERKELEY_1904: &str = "literature/berkeley-saturated-solutions-1904";

fn reviewed_solubility(key: &str) -> Option<ReviewedSolubility> {
    let (source, cold_k, measured) = match key {
        "I2" => ("literature/hartley-campbell-iodine-water", 298.15, true),
        "BaSO4" => (MELCHER_1910, 298.15, true),
        "Fe(OH)3" => (ALMKVIST_1918, 293.15, true),
        "CuO" => (PECHET_1940, 298.15, true),
        // 2026-09-21, the second tranche. Melcher prints no 25 °C row for
        // silver chloride, so its cold anchor is his 18 °C one and this
        // table says 291.15 rather than 293.15; gypsum is Table XI read as
        // the DIHYDRATE, which is the solid this registry keys.
        "AgCl" => (MELCHER_1910, 291.15, true),
        "gypsum" => (MELCHER_1910, 291.15, true),
        "Ca(OH)2" => (BATES_1956, 293.15, true),
        "NaCl" => (BERKELEY_1904, 288.35, true),
        "KCl" => (BERKELEY_1904, 292.70, true),
        "Mg(OH)2" => (MCGEE_1977, 298.15, false),
        // 2026-11-25: bromine, one HSDB 25 C point converted to g/100 mL.
        "Br2" => ("literature/hsdb-bromine-water", 298.15, false),
        "urea" => ("literature/hsdb-urea-water", 298.15, false),
        _ => return None,
    };
    Some(ReviewedSolubility {
        source,
        cold_k,
        measured,
    })
}

/// `measured` is a claim about the people who did the experiment, not about
/// this project, and the band stays open because nobody has read any of
/// these papers for one — which is why this pairs `Measured` with
/// `Unestablished` rather than with `NotReported`.
fn assert_reviewed_solubility(
    quantity: &NumericRecord,
    value: f64,
    phase: Phase,
    reviewed: &ReviewedSolubility,
    temperature_k: f64,
) {
    assert_eq!(quantity.value, value);
    assert_eq!(quantity.unit.symbol, "g/100mL");
    assert_eq!(quantity.unit.dimension, Dimension::MassConcentration);
    assert_eq!(quantity.conditions.phase, Some(phase));
    let temperature = quantity
        .conditions
        .temperature
        .as_ref()
        .expect("a reviewed solubility states the temperature it was measured at");
    assert_eq!(
        (temperature.lower, temperature.upper),
        (temperature_k, temperature_k)
    );
    assert_eq!(quantity.uncertainty, Uncertainty::Unestablished);
    assert_eq!(quantity.source_id, reviewed.source);
    if reviewed.measured {
        assert!(matches!(quantity.method, Method::Measured(_)));
    } else {
        assert!(matches!(quantity.method, Method::Derived(_)));
    }
}

fn assert_missing_parameter(document: &RegistryDocument, id: &str) {
    assert!(
        document
            .model_parameters
            .iter()
            .all(|record| record.id != id),
        "unexpected model parameter {id}"
    );
}

fn parameter<'a>(
    document: &'a RegistryDocument,
    id: &str,
) -> &'a kerotakis_data::ModelParameterRecord {
    document
        .model_parameters
        .iter()
        .find(|record| record.id == id)
        .unwrap_or_else(|| panic!("missing model parameter {id}"))
}

fn assert_imported_quantity(
    quantity: &NumericRecord,
    value: f64,
    symbol: &str,
    dimension: Dimension,
    phase: Phase,
    source_id: &str,
) {
    assert_eq!(quantity.value, value);
    assert_eq!(quantity.unit.symbol, symbol);
    assert_eq!(quantity.unit.dimension, dimension);
    assert_eq!(quantity.conditions.phase, Some(phase));
    assert_eq!(quantity.uncertainty, Uncertainty::Unestablished);
    assert_eq!(quantity.source_id, source_id);
    assert_eq!(quantity.method, Method::Imported(IMPORT_METHOD.to_string()));
}

fn assert_imported_evidence(source_id: &str, method: &Method, expected_source: &str) {
    assert_eq!(source_id, expected_source);
    assert_eq!(method, &Method::Imported(IMPORT_METHOD.to_string()));
}

/// The species the heat-capacity curve tranche covers, written out here
/// rather than read from the exporter's own table, for the same reason
/// `RESISTIVITY_KEYS` is: a test that derives its expectation from the code
/// under test agrees with that code however wrong it is.
const CURVE_KEYS: &[&str] = &[
    "Ag", "Al", "C", "CO", "CO2", "Ca(OH)2", "CaCO3", "CaO", "Cl2", "Cu", "Cu2O", "CuO", "Fe",
    "Fe(OH)2", "Fe(OH)3", "Fe2O3", "H2", "KCl", "Mg", "Mg(OH)2", "MgCO3", "MgO", "N2", "Na2CO3",
    "Na2SO4", "NaCl", "NaOH", "O2", "Pb", "S", "SO2", "SiO2", "Zn", "butane", "methane", "propane",
    "water",
];

#[test]
fn the_heat_capacity_curve_tranche_survives_the_round_trip() {
    let document = export_current_registry().expect("export current registry");
    document.validate().expect("export validates");

    let mut covered: Vec<&str> = document
        .heat_capacity_polynomials
        .iter()
        .map(|record| record.species_id.as_str())
        .collect();
    covered.sort_unstable();
    covered.dedup();
    assert_eq!(covered, CURVE_KEYS);

    // Water is the one species with three curves, one per phase, and that
    // is the whole reason the record carries a phase at all.
    let water: Vec<Phase> = document
        .heat_capacity_polynomials
        .iter()
        .filter(|record| record.species_id == "water")
        .map(|record| record.phase)
        .collect();
    assert_eq!(water, vec![Phase::Solid, Phase::Liquid, Phase::Gas]);

    // One source record, cited by every curve and by nothing else, and it
    // is NASA's file rather than ours.
    let source = document
        .sources
        .iter()
        .filter(|source| source.id == "us-federal/nasa-cea-thermo-inp-v1")
        .collect::<Vec<_>>();
    assert_eq!(source.len(), 1);
    assert_eq!(source[0].lane, SourceLane::Runtime);
    assert_eq!(source[0].licence, "Apache-2.0");
    assert_eq!(
        source[0].origin.as_deref(),
        Some("vendor/nasa-cea/thermo.inp")
    );
    for record in &document.heat_capacity_polynomials {
        assert_eq!(
            record.evidence.source_id, "us-federal/nasa-cea-thermo-inp-v1",
            "{} cites something else",
            record.species_id
        );
        assert_eq!(record.unit.dimension, Dimension::MolarHeatCapacity);
        assert!(
            record.boundary.is_some(),
            "{}: a curve must say what it does not claim",
            record.species_id
        );
        for interval in &record.intervals {
            assert_eq!(
                interval.coefficients.len(),
                record.form.coefficient_count(),
                "{} interval {}-{} K",
                record.species_id,
                interval.t_min_k,
                interval.t_max_k
            );
        }
    }

    // Every curve in the runtime table came back out, and nothing else did.
    assert_eq!(
        document.heat_capacity_polynomials.len(),
        REGISTRY
            .iter()
            .map(|species| species.heat_capacity_polys.len())
            .sum::<usize>()
    );
}

fn has_optical(species: &SpeciesData) -> bool {
    species.appearance.is_some()
        || species.flame_colour.is_some()
        || species.colour.is_some()
        || species.spectrum.is_some()
}

fn phase(value: LegacyPhase) -> Phase {
    match value {
        LegacyPhase::Solid => Phase::Solid,
        LegacyPhase::Liquid => Phase::Liquid,
        LegacyPhase::Aqueous => Phase::Aqueous,
        LegacyPhase::Gas => Phase::Gas,
    }
}

fn rgb_hex(colour: Colour) -> String {
    format!("#{:02X}{:02X}{:02X}", colour.r, colour.g, colour.b)
}

/// The reach of the atomic-weight table, as a number rather than as a
/// description.
///
/// The count is written down in `MOLAR_MASSES_WITH_A_BAND` and in
/// `docs/registry-uncertainty-and-measurement.md`, and it is the honest
/// answer to "how far does this pattern go": five element rows reach 67 of
/// the registry's 186 molar masses, and the remaining 120 are waiting on
/// twenty-one more rows and five decisions. A reader who widens the table
/// moves this number deliberately.
#[test]
fn the_atomic_weight_table_reaches_the_molar_masses_it_is_said_to_reach() {
    let document = export_current_registry().expect("export current registry");
    let masses: Vec<_> = document
        .phase_thermodynamics
        .iter()
        .filter(|record| record.property == PhaseProperty::MolarMass)
        .collect();
    assert_eq!(masses.len(), 279, "one molar mass per species");
    let with_band = masses
        .iter()
        .filter(|record| matches!(record.quantity.uncertainty, Uncertainty::Interval { .. }))
        .count();
    assert_eq!(
        with_band, MOLAR_MASSES_WITH_A_BAND,
        "the five-element atomic-weight table reaches a different number of \
         molar masses than the report says it does"
    );

    // The three the colligative family runs on, with the bands written out
    // rather than recomputed here.
    for (key, lower, upper) in [
        ("water", 18.014_71, 18.015_99),
        ("NaCl", 58.435_769, 58.446_77),
        ("sucrose", 342.277_01, 342.315_09),
    ] {
        let record = masses
            .iter()
            .find(|record| record.species_id == key)
            .unwrap_or_else(|| panic!("no molar mass for {key}"));
        let Uncertainty::Interval {
            lower: got_lower,
            upper: got_upper,
        } = record.quantity.uncertainty
        else {
            panic!("{key} molar mass carries no interval");
        };
        assert!(
            (got_lower - lower).abs() < 1e-9 && (got_upper - upper).abs() < 1e-9,
            "{key} band is [{got_lower}, {got_upper}], expected [{lower}, {upper}]"
        );
        assert!(got_lower <= record.quantity.value && record.quantity.value <= got_upper);
    }
}

/// `measured` is no longer empty, and it is empty of everything else.
///
/// Six records in the registry have a source that is itself the experiment.
/// Asserting the exact set keeps two opposite mistakes visible: a record
/// quietly claiming a measurement it cannot support, and one of these losing
/// the claim in a regeneration.
///
/// The second arrived on 2026-09-15 with water's enthalpy of vaporisation,
/// which had no source of any kind until then. Its source is Osborne,
/// Stimson and Ginnings's 1939 calorimetry rather than a table repeating it,
/// which is the line this field draws.
///
/// Four more arrived on 2026-09-21 with the sparingly soluble solids'
/// reviewed solubilities: Melcher's 1910 conductometry for barium sulphate
/// (two of the four are his 25 °C and 100 °C rows), Almkvist's 1918
/// colorimetry for ferric hydroxide, and Pechet's 1940 dialysis for cupric
/// oxide.
///
/// Six more arrived the same day, once `saturation_moves` stopped being
/// solution-blind and the five solids #699 had sourced could ship: Melcher
/// again for silver chloride and for gypsum AS THE DIHYDRATE (two rows
/// each, his cold and 100 °C columns), Bates, Bower and Smith's 1956
/// titration for calcium hydroxide, and the Earl of Berkeley's 1904
/// gravimetry for sodium and potassium chloride.
///
/// BRUCITE IS DELIBERATELY NOT HERE. Its source publishes a solubility
/// product, so its record claims `derived` and `reviewed_solubility` says
/// so; a regeneration that promoted it would be claiming somebody weighed
/// a number nobody weighed, and this list is where that would show.
#[test]
fn twelve_records_claim_their_source_is_the_measurement() {
    let document = export_current_registry().expect("export current registry");
    let measured: Vec<&str> = document
        .model_parameters
        .iter()
        .map(|record| (&record.quantity, record.id.as_str()))
        .chain(
            document
                .phase_thermodynamics
                .iter()
                .map(|record| (&record.quantity, record.id.as_str())),
        )
        .filter(|(quantity, _)| matches!(quantity.method, Method::Measured(_)))
        .map(|(_, id)| id)
        .collect();
    assert_eq!(
        measured,
        vec![
            "aqueous-solubility/NaCl",
            "aqueous-solubility/AgCl",
            "aqueous-solubility-100c/AgCl",
            "aqueous-solubility/Ca(OH)2",
            "aqueous-solubility/CuO",
            "aqueous-solubility/KCl",
            "aqueous-solubility/gypsum",
            "aqueous-solubility-100c/gypsum",
            "aqueous-solubility/I2",
            "aqueous-solubility/Fe(OH)3",
            "aqueous-solubility/BaSO4",
            "aqueous-solubility-100c/BaSO4",
            "enthalpy-of-vaporisation/water",
        ],
        "the registry's measured records are the iodine solubility Hartley \
         and Campbell determined in 1908, the sparingly soluble solids \
         Melcher determined in 1910, Almkvist in 1918 and Pechet in 1940, \
         and the heat of vaporization Osborne, Stimson and Ginnings \
         determined in 1939"
    );
}

/// No record claims a source said something about a band that nobody read.
///
/// `NotReported` is a finding — "the source was read and quotes none" — and
/// the registry held none of them until 2026-09-15. It held 1093 records
/// claiming it before the distinction existed, which is the defect #608
/// closed by emptying the kind entirely.
///
/// **The first one is bought here, and it is the only one.** Osborne,
/// Stimson and Ginnings (1939) was opened for a band and declines to give
/// one in its own words: "this agreement must not be taken as an estimate of
/// the accuracy of the results, since it takes no account of unknown
/// systematic errors, which may well be larger than the accidental errors."
/// That is what this kind is for, and it is the reading that #608 said would
/// have to be in hand before this assertion changed.
///
/// The fusion record beside it is deliberately NOT here. `thermo.inp` does
/// not print an enthalpy of fusion at all - the value is a difference of two
/// fitted polynomials - so there is no quantity in that file for it to have
/// quoted a band on, and `unestablished` is the honest kind.
#[test]
fn the_only_source_read_for_a_band_and_quoting_none_is_the_1939_calorimetry() {
    let document = export_current_registry().expect("export current registry");
    let claimed: Vec<&str> = document
        .phase_thermodynamics
        .iter()
        .map(|record| (&record.quantity, record.id.as_str()))
        .chain(
            document
                .model_parameters
                .iter()
                .map(|record| (&record.quantity, record.id.as_str())),
        )
        .filter(|(quantity, _)| quantity.uncertainty == Uncertainty::NotReported)
        .map(|(_, id)| id)
        .collect();
    assert_eq!(
        claimed,
        vec!["enthalpy-of-vaporisation/water"],
        "a record here says its source was read and quotes no uncertainty; \
         exactly one source in this registry has been read for one, and it \
         is the 1939 NBS calorimetry behind water's heat of vaporization"
    );
}
