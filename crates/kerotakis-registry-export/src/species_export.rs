//! Species, optical, and model-parameter export records.

use super::*;

pub(super) fn export_species(
    document: &mut RegistryDocument,
    species: &SpeciesData,
) -> Result<(), String> {
    let source_id = match species.key {
        "isopropanol" => ISOPROPANOL_SOURCE.to_string(),
        "sucrose" => SUCROSE_SOURCE.to_string(),
        "Fe2O3" => IRON_III_OXIDE_SOURCE.to_string(),
        "epsomite" => EPSOMITE_SOURCE.to_string(),
        "chalcanthite" => CHALCANTHITE_SOURCE.to_string(),
        "SiO2" => SILICA_SOURCE.to_string(),
        "Cu2O" => "kerotakis/cu2o-reviewed-properties-v1".to_string(),
        "Na2S" => "kerotakis/na2s-reviewed-properties-v1".to_string(),
        "tartaric_acid" => "kerotakis/t5-tartaric-acid-teaching-v1".to_string(),
        "(NH4)2CO3" => "kerotakis/t5-ammonium-carbonate-teaching-v1".to_string(),
        "lactose" => "kerotakis/t5-lactose-teaching-v1".to_string(),
        "casein" => "kerotakis/t5-casein-teaching-v1".to_string(),
        "luminol" => "kerotakis/t5-luminol-teaching-v1".to_string(),
        _ => format!("legacy/{}", species.key),
    };
    let curated_isopropanol = species.key == "isopropanol";
    let curated_sucrose = species.key == "sucrose";
    let curated_iron_iii_oxide = species.key == "Fe2O3";
    let curated_epsomite = species.key == "epsomite";
    let curated_chalcanthite = species.key == "chalcanthite";
    let curated_silica = species.key == "SiO2";
    let runtime_source = curated_isopropanol
        || curated_sucrose
        || curated_iron_iii_oxide
        || curated_epsomite
        || curated_chalcanthite
        || curated_silica
        || species.key == "Cu2O"
        || species.key == "Na2S"
        || matches!(
            species.key,
            "tartaric_acid" | "(NH4)2CO3" | "lactose" | "casein" | "luminol"
        );
    document.sources.push(SourceRecord {
        id: source_id.clone(),
        citation: species.provenance.to_string(),
        licence: match species.key {
            "isopropanol" => "LicenseRef-US-Public-Domain",
            "sucrose" | "Cu2O" | "Na2S" | "tartaric_acid" | "(NH4)2CO3" | "lactose" | "casein"
            | "luminol" => "CC-BY-4.0",
            "Fe2O3" => "LicenseRef-US-Public-Domain",
            "epsomite" => "LicenseRef-US-Public-Domain",
            "chalcanthite" => "LicenseRef-US-Public-Domain",
            "SiO2" => "LicenseRef-US-Public-Domain",
            _ => LEGACY_LICENCE,
        }
        .to_string(),
        lane: if runtime_source {
            SourceLane::Runtime
        } else {
            SourceLane::BuildOracle
        },
        origin: Some(match species.key {
            "isopropanol" => "https://pubchem.ncbi.nlm.nih.gov/compound/3776".to_string(),
            "sucrose" => "crates/kerotakis-registry-export/src/lib.rs".to_string(),
            "Fe2O3" => "vendor/nasa-cea/thermo.inp".to_string(),
            "epsomite" => "vendor/iphreeqc/database/wateq4f.dat".to_string(),
            "chalcanthite" => "vendor/iphreeqc/database/wateq4f.dat".to_string(),
            "SiO2" => "https://pubchem.ncbi.nlm.nih.gov/compound/24261".to_string(),
            "Cu2O" | "Na2S" | "tartaric_acid" | "(NH4)2CO3" | "lactose" | "casein" | "luminol" => {
                "data/registry/registry-source-v1.json".to_string()
            }
            _ => "crates/kerotakis-core/src/species.rs".to_string(),
        }),
        revision: match species.key {
            "isopropanol" => Some("CID 3776".to_string()),
            "sucrose" => Some("v1".to_string()),
            "Fe2O3" => Some("NASA CEA Fe2O3(cr), PubChem CID 14833".to_string()),
            "epsomite" => Some("USGS WATEQ4F Epsomite, PubChem CID 24843".to_string()),
            "chalcanthite" => Some("USGS WATEQ4F Chalcanthite".to_string()),
            "SiO2" => Some("PubChem CID 24261".to_string()),
            "Cu2O" => Some("Cu2O reviewed properties v1".to_string()),
            "Na2S" => Some("Na2S reviewed properties v1".to_string()),
            "tartaric_acid" | "(NH4)2CO3" | "lactose" | "casein" | "luminol" => {
                Some("T5 v1".to_string())
            }
            _ => None,
        },
        retrieved: runtime_source.then(|| {
            if species.key == "Cu2O" {
                "2026-11-14".to_string()
            } else if species.key == "Na2S" {
                "2026-11-19".to_string()
            } else if curated_chalcanthite {
                "2026-08-29".to_string()
            } else if matches!(
                species.key,
                "tartaric_acid" | "(NH4)2CO3" | "lactose" | "casein" | "luminol"
            ) {
                "2026-12-18".to_string()
            } else {
                "2026-08-27".to_string()
            }
        }),
    });

    let mut identifiers = BTreeMap::new();
    if !species.inchikey.is_empty() {
        identifiers.insert("inchikey".to_string(), species.inchikey.to_string());
    }
    document.identities.push(IdentityRecord {
        id: species.key.to_string(),
        canonical_key: if species.inchikey.is_empty() {
            format!("legacy:species/{}", species.key)
        } else {
            species.inchikey.to_string()
        },
        name: species.name.to_string(),
        identifiers,
        synonyms: Vec::new(),
        evidence: evidence(&source_id),
    });

    let formula = parse_formula(species.formula)
        .map_err(|error| format!("{} formula '{}': {error}", species.key, species.formula))?;
    document.compositions.push(CompositionRecord {
        id: format!("composition/{}", species.key),
        species_id: species.key.to_string(),
        formula: species.formula.to_string(),
        elements: formula
            .counts
            .into_iter()
            .map(|(element, count)| ElementAmount {
                element,
                count: exact_number(count, "1", Dimension::Dimensionless, &source_id),
            })
            .collect(),
        net_charge: exact_number(formula.charge, "1", Dimension::Dimensionless, &source_id),
        evidence: evidence(&source_id),
    });

    let phase = phase(species.standard_phase);
    for (suffix, property, value, symbol, dimension) in [
        (
            "molar-mass",
            PhaseProperty::MolarMass,
            species.molar_mass,
            "g/mol",
            Dimension::MolarMass,
        ),
        (
            "heat-capacity",
            PhaseProperty::MolarHeatCapacity,
            species.heat_capacity,
            "J/(mol.K)",
            Dimension::MolarHeatCapacity,
        ),
        (
            "density",
            PhaseProperty::MassDensity,
            species.density,
            "g/mL",
            Dimension::MassDensity,
        ),
    ] {
        document
            .phase_thermodynamics
            .push(PhaseThermodynamicRecord {
                id: format!("{suffix}/{}", species.key),
                species_id: species.key.to_string(),
                phase,
                property,
                quantity: imported_number(value, symbol, dimension, phase, &source_id),
            });
    }

    // The temperature dependence of that heat capacity, where a published
    // curve exists. One record per phase: ice, liquid water and steam are
    // three curves and the file says so three times.
    for curve in species.heat_capacity_polys {
        // `phase` the local binding above shadows `phase` the function, so
        // this one takes the long way round to the same call.
        let curve_phase = self::phase(curve.phase);
        let form = match curve.intervals.first().map(|i| i.form) {
            Some(CpForm::Nasa9) | None => HeatCapacityForm::Nasa9,
            Some(CpForm::Shomate) => HeatCapacityForm::Shomate,
        };
        document
            .heat_capacity_polynomials
            .push(HeatCapacityPolynomialRecord {
                id: format!(
                    "heat-capacity-polynomial/{}/{}",
                    species.key,
                    phase_slug(curve_phase)
                ),
                species_id: species.key.to_string(),
                phase: curve_phase,
                form,
                unit: Unit {
                    symbol: "J/(mol.K)".to_string(),
                    dimension: Dimension::MolarHeatCapacity,
                },
                intervals: curve
                    .intervals
                    .iter()
                    .map(|interval| HeatCapacityInterval {
                        t_min_k: interval.t_min,
                        t_max_k: interval.t_max,
                        coefficients: interval.coefficients[..form.coefficient_count()].to_vec(),
                        reference: interval.reference.to_string(),
                    })
                    .collect(),
                boundary: Some(curve.boundary.to_string()),
                evidence: Evidence {
                    source_id: HEAT_CAPACITY_CURVE_SOURCE.to_string(),
                    method: Method::Imported(curve.method.to_string()),
                },
            });
    }
    // EXP-33: melting/boiling ride the typed properties; sublimation,
    // decomposition and dehydration ride `Other`, because the schema has no
    // variant for them and inventing one would claim a dimension check the
    // schema cannot make. Every record carries the same transition source.
    if let Some(t) = species.transitions {
        for (suffix, property, value) in [
            (
                "melting-point",
                PhaseProperty::MeltingTemperature,
                t.melting_k,
            ),
            (
                "boiling-point",
                PhaseProperty::BoilingTemperature,
                t.boiling_k,
            ),
            (
                "sublimation-point",
                PhaseProperty::Other("sublimation_temperature".to_string()),
                t.sublimation_k,
            ),
            (
                "decomposition-point",
                PhaseProperty::Other("decomposition_temperature".to_string()),
                t.decomposition_k,
            ),
            (
                "dehydration-point",
                PhaseProperty::Other("dehydration_temperature".to_string()),
                t.dehydration_k,
            ),
        ] {
            let Some(value) = value else { continue };
            document
                .phase_thermodynamics
                .push(PhaseThermodynamicRecord {
                    id: format!("{suffix}/{}", species.key),
                    species_id: species.key.to_string(),
                    phase,
                    property,
                    quantity: NumericRecord {
                        value,
                        unit: Unit {
                            symbol: "K".to_string(),
                            dimension: Dimension::Temperature,
                        },
                        conditions: Applicability {
                            phase: Some(phase),
                            pressure: Some(Interval {
                                lower: 101_325.0,
                                upper: 101_325.0,
                                unit: Unit {
                                    symbol: "Pa".to_string(),
                                    dimension: Dimension::Pressure,
                                },
                            }),
                            notes: t.boundary.map(str::to_string),
                            ..Applicability::default()
                        },
                        uncertainty: Uncertainty::Unestablished,
                        source_id: transition_source_id(species.key)?,
                        method: Method::Curated(
                            "EXP-33 transition value, re-sourced 2026-11-11: transcribed from \
                             the primary measurement or public-domain table named in the \
                             source citation"
                                .to_string(),
                        ),
                    },
                });
        }
    }
    if let Some(value) = species.dissolution_enthalpy_kj {
        document
            .phase_thermodynamics
            .push(PhaseThermodynamicRecord {
                id: format!("dissolution-enthalpy/{}", species.key),
                species_id: species.key.to_string(),
                phase,
                property: PhaseProperty::EnthalpyOfDissolution,
                quantity: NumericRecord {
                    value,
                    unit: Unit {
                        symbol: "kJ/mol".to_string(),
                        dimension: Dimension::MolarEnergy,
                    },
                    conditions: Applicability {
                        phase: Some(phase),
                        notes: DISSOLUTION_NOTES
                            .iter()
                            .find(|(key, _)| *key == species.key)
                            .map(|(_, note)| (*note).to_string()),
                        ..Applicability::default()
                    },
                    uncertainty: Uncertainty::Unestablished,
                    source_id: DISSOLUTION_SOURCE.to_string(),
                    method: Method::Curated(DISSOLUTION_METHOD.to_string()),
                },
            });
    }

    // The solvent's two latent heats. See `LATENT_HEATS` for why they are a
    // tranche of their own and why the two rows do not share a source.
    for (_, prefix, kind, value) in LATENT_HEATS
        .iter()
        .filter(|(key, _, _, _)| *key == species.key)
    {
        let (property, transition_k, source_id, method) = match kind {
            LatentHeatKind::Fusion => (
                PhaseProperty::EnthalpyOfFusion,
                273.15,
                HEAT_CAPACITY_CURVE_SOURCE,
                Method::Derived(LATENT_HEAT_FUSION_METHOD.to_string()),
            ),
            LatentHeatKind::Vaporisation => (
                PhaseProperty::EnthalpyOfVaporisation,
                373.15,
                LATENT_HEAT_VAPORISATION_SOURCE,
                Method::Measured(LATENT_HEAT_VAPORISATION_METHOD.to_string()),
            ),
        };
        document
            .phase_thermodynamics
            .push(PhaseThermodynamicRecord {
                id: format!("{prefix}/{}", species.key),
                species_id: species.key.to_string(),
                phase,
                property,
                quantity: NumericRecord {
                    value: *value,
                    unit: Unit {
                        symbol: "J/mol".to_string(),
                        dimension: Dimension::MolarEnergy,
                    },
                    conditions: Applicability {
                        phase: Some(phase),
                        temperature: Some(Interval {
                            lower: transition_k,
                            upper: transition_k,
                            unit: Unit {
                                symbol: "K".to_string(),
                                dimension: Dimension::Temperature,
                            },
                        }),
                        pressure: Some(Interval {
                            lower: 101_325.0,
                            upper: 101_325.0,
                            unit: Unit {
                                symbol: "Pa".to_string(),
                                dimension: Dimension::Pressure,
                            },
                        }),
                        notes: Some(
                            "at the normal transition temperature and one atmosphere; no \
                             temperature dependence is claimed, and the relations in \
                             kerotakis_core::states that use it say in their own comments \
                             how far a constant latent heat carries"
                                .to_string(),
                        ),
                        ..Applicability::default()
                    },
                    uncertainty: match kind {
                        LatentHeatKind::Fusion => Uncertainty::Unestablished,
                        LatentHeatKind::Vaporisation => Uncertainty::NotReported,
                    },
                    source_id: source_id.to_string(),
                    method,
                },
            });
    }

    // The same escape the transition temperatures take, for the same
    // reason: the schema has no `ElectricalResistivity` property and
    // inventing one would claim a dimension check the schema cannot make.
    if let Some((_, value, note)) = RESISTIVITY.iter().find(|(key, _, _)| *key == species.key) {
        document
            .phase_thermodynamics
            .push(PhaseThermodynamicRecord {
                id: format!("electrical-resistivity/{}", species.key),
                species_id: species.key.to_string(),
                phase,
                property: PhaseProperty::Other("electrical_resistivity".to_string()),
                quantity: NumericRecord {
                    value: *value,
                    unit: Unit {
                        symbol: "Ohm.m".to_string(),
                        dimension: Dimension::Other("electrical_resistivity".to_string()),
                    },
                    conditions: Applicability {
                        temperature: Some(Interval {
                            lower: 293.15,
                            upper: 293.15,
                            unit: Unit {
                                symbol: "K".to_string(),
                                dimension: Dimension::Temperature,
                            },
                        }),
                        phase: Some(phase),
                        notes: Some((*note).to_string()),
                        ..Applicability::default()
                    },
                    uncertainty: Uncertainty::Unestablished,
                    source_id: RESISTIVITY_SOURCE.to_string(),
                    method: Method::Curated(RESISTIVITY_METHOD.to_string()),
                },
            });
    }

    export_optical(document, species, &source_id, phase);
    export_model_parameters(document, species, &source_id);
    Ok(())
}

fn export_optical(
    document: &mut RegistryDocument,
    species: &SpeciesData,
    source_id: &str,
    phase: Phase,
) {
    if species.appearance.is_none()
        && species.flame_colour.is_none()
        && species.colour.is_none()
        && species.spectrum.is_none()
    {
        return;
    }
    let spectrum = species
        .spectrum
        .copied()
        .into_iter()
        .flat_map(|values| BAND_NM.into_iter().zip(values))
        .map(|(wavelength, molar_absorptivity)| SpectralSample {
            wavelength: imported_number(wavelength, "nm", Dimension::Wavelength, phase, source_id),
            molar_absorptivity: imported_number(
                molar_absorptivity,
                "L/(mol.cm)",
                Dimension::MolarAbsorptivity,
                phase,
                source_id,
            ),
        })
        .collect();
    document.optical.push(OpticalRecord {
        id: format!("optical/{}", species.key),
        species_id: species.key.to_string(),
        phase,
        appearance: species.appearance.map(str::to_string),
        flame_colour: species.flame_colour.map(str::to_string),
        reflective_srgb: species.colour.map(rgb_hex),
        spectrum,
        evidence: evidence(source_id),
    });
}

fn export_model_parameters(
    document: &mut RegistryDocument,
    species: &SpeciesData,
    source_id: &str,
) {
    document.model_parameters.push(ModelParameterRecord {
        id: format!("dissolves-without-speciation/{}", species.key),
        subject: ModelSubject::Species(species.key.to_string()),
        model: "legacy-runtime".to_string(),
        parameter: "dissolves-without-speciation".to_string(),
        quantity: exact_number(
            if species.dissolves_without_speciation {
                1.0
            } else {
                0.0
            },
            "1",
            Dimension::Dimensionless,
            source_id,
        ),
    });
    if let Some(solubility) = species.aqueous_solubility_g_per_100_ml {
        document.model_parameters.push(ModelParameterRecord {
            id: format!("aqueous-solubility/{}", species.key),
            subject: ModelSubject::Species(species.key.to_string()),
            model: "bounded-room-temperature-dissolution".to_string(),
            parameter: "aqueous-solubility-g-per-100-ml".to_string(),
            quantity: imported_number(
                solubility,
                "g/100mL",
                Dimension::MassConcentration,
                phase(species.standard_phase),
                source_id,
            ),
        });
    }
    if let Some(hot) = species.aqueous_solubility_g_per_100_ml_at_100c {
        document.model_parameters.push(ModelParameterRecord {
            id: format!("aqueous-solubility-100c/{}", species.key),
            subject: ModelSubject::Species(species.key.to_string()),
            model: "two-point-temperature-dependent-dissolution".to_string(),
            parameter: "aqueous-solubility-g-per-100-ml-at-100c".to_string(),
            quantity: imported_number(
                hot,
                "g/100mL",
                Dimension::MassConcentration,
                phase(species.standard_phase),
                source_id,
            ),
        });
    }
    if let Some(colour) = species.colour {
        document.model_parameters.push(ModelParameterRecord {
            id: format!("legacy-tint-strength/{}", species.key),
            subject: ModelSubject::Species(species.key.to_string()),
            model: "legacy-tint".to_string(),
            parameter: "strength".to_string(),
            quantity: imported_number(
                colour.strength,
                "L/(mol.cm)",
                Dimension::MolarAbsorptivity,
                phase(species.standard_phase),
                source_id,
            ),
        });
    }
    if let Some(temperature) = species.forms_only_above_k {
        document.model_parameters.push(ModelParameterRecord {
            id: format!("forms-only-above/{}", species.key),
            subject: ModelSubject::Species(species.key.to_string()),
            model: "legacy-metastability".to_string(),
            parameter: "forms-only-above".to_string(),
            quantity: imported_number(
                temperature,
                "K",
                Dimension::Temperature,
                phase(species.standard_phase),
                source_id,
            ),
        });
    }
    if species.magnetic {
        document.model_parameters.push(ModelParameterRecord {
            id: format!("magnetic/{}", species.key),
            subject: ModelSubject::Species(species.key.to_string()),
            model: "legacy-runtime".to_string(),
            parameter: "magnetic".to_string(),
            quantity: exact_number(1.0, "1", Dimension::Dimensionless, source_id),
        });
    }
}

fn imported_number(
    value: f64,
    symbol: &str,
    dimension: Dimension,
    phase: Phase,
    source_id: &str,
) -> NumericRecord {
    NumericRecord {
        value,
        unit: Unit {
            symbol: symbol.to_string(),
            dimension,
        },
        conditions: Applicability {
            phase: Some(phase),
            ..Applicability::default()
        },
        uncertainty: Uncertainty::Unestablished,
        source_id: source_id.to_string(),
        method: Method::Imported(IMPORT_METHOD.to_string()),
    }
}

fn exact_number(value: f64, symbol: &str, dimension: Dimension, source_id: &str) -> NumericRecord {
    NumericRecord {
        value,
        unit: Unit {
            symbol: symbol.to_string(),
            dimension,
        },
        conditions: Applicability::default(),
        uncertainty: Uncertainty::Exact,
        source_id: source_id.to_string(),
        method: Method::Derived("parsed from the verbatim legacy declaration".to_string()),
    }
}

fn evidence(source_id: &str) -> Evidence {
    Evidence {
        source_id: source_id.to_string(),
        method: Method::Imported(IMPORT_METHOD.to_string()),
    }
}

fn phase(value: LegacyPhase) -> Phase {
    match value {
        LegacyPhase::Solid => Phase::Solid,
        LegacyPhase::Liquid => Phase::Liquid,
        LegacyPhase::Aqueous => Phase::Aqueous,
        LegacyPhase::Gas => Phase::Gas,
    }
}

/// The record id spelling of a phase, matching the schema's own
/// `snake_case` serialisation so a reader can grep the id and the field and
/// find the same word.
fn phase_slug(value: Phase) -> &'static str {
    match value {
        Phase::Solid => "solid",
        Phase::Liquid => "liquid",
        Phase::Aqueous => "aqueous",
        Phase::Gas => "gas",
        Phase::Plasma => "plasma",
        Phase::Supercritical => "supercritical",
    }
}

fn rgb_hex(colour: Colour) -> String {
    format!("#{:02X}{:02X}{:02X}", colour.r, colour.g, colour.b)
}
