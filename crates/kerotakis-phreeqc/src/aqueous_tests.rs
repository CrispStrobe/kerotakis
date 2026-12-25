//! Inline unit tests extracted from `aqueous.rs` to keep the production
//! PHREEQC adapter readable.

use super::*;

#[cfg(test)]
mod numerical_water_activity_tests {
    use super::{
        numerical_species_distribution, ExternalGas, ExternalGasKind, PhreeqcEquilibrator, Problem,
        SecondaryDisposition, SecondaryFirstHint,
    };
    use kerotakis_core::{Moles, Phase, Portion, SpeciesId, Vessel, VesselId};

    const REPORT: &str = "Distribution of species\nH2O 5.551e+01 9.500e-01 1.744 -0.022 0.0\nNa+ 1.000e+00 0.7000 0 -0.15 -0.15\n-----\n";

    fn rows(value: &str) -> Vec<Vec<String>> {
        vec![
            vec!["la_H2O".into(), "particle_molality".into()],
            vec![value.into(), "1.0".into()],
        ]
    }

    #[test]
    fn numerical_particle_census_uses_final_precise_native_value() {
        let mut selected = rows("-0.1");
        selected.push(vec!["-0.2".into(), "1.234567891234".into()]);
        assert_eq!(
            super::numerical_particle_molality(&selected).unwrap(),
            1.234567891234
        );
        assert_eq!(
            super::parse_species_distribution(REPORT)
                .iter()
                .filter(|species| species.name != "H2O")
                .map(|species| species.molality)
                .sum::<f64>(),
            1.0
        );
        assert_eq!(
            super::numerical_particle_molality(&[
                vec!["particle_molality".into()],
                vec!["0".into()]
            ])
            .unwrap(),
            0.0
        );
    }

    #[test]
    fn invalid_particle_census_refuses_without_report_fallback() {
        for bad in ["NaN", "inf", "-inf", "-0.001", "invalid"] {
            let mut selected = rows("-0.1");
            selected[1][1] = bad.into();
            assert!(
                numerical_species_distribution(REPORT, &selected).is_err(),
                "{bad}"
            );
        }
        for selected in [
            vec![],
            vec![vec!["particle_molality".into()]],
            vec![vec!["particle_molality".into()], vec![]],
            vec![
                vec!["particle_molality".into(), "particle_molality".into()],
                vec!["1".into(), "2".into()],
            ],
            vec![vec!["la_H2O".into()], vec!["0".into()]],
        ] {
            assert!(super::numerical_particle_molality(&selected).is_err());
        }
    }

    #[test]
    fn numerical_activity_keeps_distinct_states_with_the_same_rounded_report() {
        for activity in [0.950001234567_f64, 0.950004567891_f64] {
            let precise =
                numerical_species_distribution(REPORT, &rows(&activity.log10().to_string()))
                    .expect("numerical water activity");
            let water = precise.iter().find(|s| s.name == "H2O").unwrap();
            assert!((water.activity - activity).abs() < 2e-15);
            assert_eq!(water.molality, 55.51);
            assert_eq!(
                precise.iter().find(|s| s.name == "Na+").unwrap().activity,
                0.7
            );
        }
    }

    #[test]
    fn numerical_activity_uses_the_final_native_solution_row() {
        let mut selected = rows("-0.1");
        selected.push(vec!["-0.2".into(), "1.0".into()]);
        let result = numerical_species_distribution(REPORT, &selected).unwrap();
        assert!(
            (result.iter().find(|s| s.name == "H2O").unwrap().activity - 10.0_f64.powf(-0.2)).abs()
                < 2e-15
        );
    }

    #[test]
    fn measured_coordinates_use_final_numerical_row_below_report_floor() {
        let species = super::parse_species_distribution(REPORT);
        let mut first = Vessel::new(VesselId(0), "numerical meters");
        let mut second = first.clone();
        let header = vec!["m_H+", "m_OH-", "m_CO2", "m_H2CO3"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>();
        let rows = |carbon: &str| {
            vec![
                header.clone(),
                vec!["1.23456789e-8", "2.34567891e-7", carbon, "0"]
                    .into_iter()
                    .map(str::to_string)
                    .collect(),
            ]
        };
        super::refresh_measured_coordinates(&mut first, &rows("4.12e-13"), &species, 0.1).unwrap();
        super::refresh_measured_coordinates(&mut second, &rows("8.24e-13"), &species, 0.1).unwrap();
        assert!((first.free_proton - 1.23456789e-9).abs() < 1e-23);
        assert!((first.free_hydroxide - 2.34567891e-8).abs() < 1e-22);
        let pressure = first.co2_partial_pressure_atm.unwrap();
        assert!(pressure > 0.0, "sub-report-floor CO2 must drive a clock");
        assert!((second.co2_partial_pressure_atm.unwrap() / pressure - 2.0).abs() < 1e-12);
        assert_eq!(first.contents, second.contents);
    }

    #[test]
    fn measured_coordinates_reject_invalid_present_cells_but_allow_legacy_absence() {
        let species = super::parse_species_distribution(REPORT);
        let mut vessel = Vessel::new(VesselId(0), "legacy meters");
        super::refresh_measured_coordinates(
            &mut vessel,
            &[vec!["unrelated".into()], vec!["0".into()]],
            &species,
            0.1,
        )
        .unwrap();
        assert_eq!(vessel.co2_partial_pressure_atm, Some(0.0));
        let mut invalid_legacy = species.clone();
        let invalid_hydroxide = invalid_legacy
            .iter_mut()
            .find(|species| species.name == "Na+")
            .unwrap();
        invalid_hydroxide.name = "OH-".to_string();
        invalid_hydroxide.molality = -1e-7;
        assert!(super::refresh_measured_coordinates(
            &mut vessel,
            &[vec!["unrelated".into()], vec!["0".into()]],
            &invalid_legacy,
            0.1,
        )
        .is_err());
        for bad in ["NaN", "inf", "-1", "not-a-number"] {
            let rows = vec![vec!["m_CO2".into()], vec![bad.into()]];
            assert!(
                super::refresh_measured_coordinates(&mut vessel, &rows, &species, 0.1).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn pure_solvent_floor_is_not_misclassified_as_unsupported_or_queried() {
        let mut solver = PhreeqcEquilibrator::new().expect("equilibrator fixture");
        let vessel = Vessel::new(VesselId(0), "pure solvent selector fixture");
        let pure_solvent = Problem {
            kgw: 0.1,
            solvent_only: true,
            clock_co2_applied_mol: 0.0,
            h2s_parcel_applied_mol: 0.0,
            nh3_parcel_applied_mol: 0.0,
            totals: vec![],
            phases: vec![],
            gases: vec![],
            external_gases: vec![],
            surfaces: vec![],
            exchanges: vec![],
            solid_solutions: vec![],
            elements: vec![],
        };
        let no_readback = |_column: &str| None;

        let floor = solver.solvent_activity_second_opinion(
            &vessel,
            &pure_solvent,
            "wateq4f",
            &no_readback,
            SecondaryFirstHint::Auto,
            None,
        );
        assert_eq!(floor.disposition, SecondaryDisposition::BelowInputFloor);
        assert_eq!(solver.engine_calls(), 0);
        assert_eq!(solver.cache_hits(), 0);
        assert_eq!(solver.solvent_activity_engine_calls, 0);
        assert_eq!(solver.solvent_activity_cache_hits, 0);

        let mut interface = pure_solvent.clone();
        interface
            .surfaces
            .push(kerotakis_core::vessel::SurfaceSites {
                label: "actual interface ownership".into(),
                model: kerotakis_core::SurfaceModel::HydrousFerricOxide,
                mass: kerotakis_core::Grams(0.09),
                specific_area_m2_per_g: 600.0,
                strong_capacity: Moles(5e-6),
                weak_capacity: Moles(2e-4),
                occupancy: vec![],
                water_release: Moles(0.0),
            });
        let unsupported_interface = solver.solvent_activity_second_opinion(
            &vessel,
            &interface,
            "wateq4f",
            &no_readback,
            SecondaryFirstHint::Auto,
            None,
        );
        assert_eq!(
            unsupported_interface.disposition,
            SecondaryDisposition::Declined(super::SecondaryDecline::Unsupported)
        );

        let mut dose = pure_solvent;
        dose.external_gases.push(ExternalGas {
            phase: "CO2(g)".into(),
            species: "CO2".into(),
            initial_moles: 1e-3,
            kind: ExternalGasKind::Dose,
        });
        let unsupported_dose = solver.solvent_activity_second_opinion(
            &vessel,
            &dose,
            "wateq4f",
            &no_readback,
            SecondaryFirstHint::Auto,
            None,
        );
        assert_eq!(
            unsupported_dose.disposition,
            SecondaryDisposition::Declined(super::SecondaryDecline::Unsupported)
        );
        assert_eq!(solver.engine_calls(), 0);
        assert_eq!(solver.cache_hits(), 0);
        assert_eq!(solver.solvent_activity_engine_calls, 0);
        assert_eq!(solver.solvent_activity_cache_hits, 0);
    }

    #[test]
    fn protonation_rebuild_preserves_positive_trace_share_of_authoritative_total() {
        use std::collections::BTreeMap;

        let total_n = 0.02;
        let nh3_fraction = 2.5e-11;
        let mut vessel = Vessel::new(VesselId(0), "water and ammonium chloride");
        vessel.contents.push(Portion {
            species: SpeciesId::new("water"),
            moles: Moles(55.508),
            phase: Phase::Liquid,
        });
        vessel.deposit(SpeciesId::new("NH4+"), Moles(total_n), Phase::Aqueous);
        vessel.deposit(SpeciesId::new("Cl-"), Moles(total_n), Phase::Aqueous);
        let problem = Problem {
            kgw: 1.0,
            solvent_only: false,
            clock_co2_applied_mol: 0.0,
            h2s_parcel_applied_mol: 0.0,
            nh3_parcel_applied_mol: 0.0,
            totals: vec![("N(-3)".into(), total_n), ("Cl".into(), total_n)],
            phases: vec![],
            gases: vec![],
            external_gases: vec![],
            surfaces: vec![],
            exchanges: vec![],
            solid_solutions: vec![],
            elements: vec!["Cl".into(), "N".into()],
        };
        let new_ions = [("N(-3)".into(), total_n), ("Cl".into(), total_n)];
        let protonation = BTreeMap::from([(
            "N(-3)".to_owned(),
            vec![("NH3", nh3_fraction), ("NH4+", 1.0 - nh3_fraction)],
        )]);

        let (_, contents) = PhreeqcEquilibrator::rebuild_contents_and_events(
            &vessel,
            &problem,
            &[],
            1.0,
            &new_ions,
            &[],
            &[],
            &[],
            &protonation,
        );
        let nh3 = contents
            .iter()
            .find(|portion| portion.species.0 == "NH3")
            .expect("positive ammonia share is retained")
            .moles
            .0;
        let reconstructed_n: f64 = contents
            .iter()
            .filter(|portion| matches!(portion.species.0.as_str(), "NH3" | "NH4+"))
            .map(|portion| portion.moles.0)
            .sum();

        assert!((nh3 - 5e-13).abs() < 1e-27);
        assert!((reconstructed_n - total_n).abs() < 1e-17);
    }

    #[test]
    fn cold_and_icy_inputs_preserve_both_source_solvent_budgets_and_temperature() {
        use kerotakis_core::{Kelvin, Moles, Phase, SpeciesId, Vessel, VesselId};
        for (temperature, ice) in [(260.12345678912345, false), (285.12345678912345, true)] {
            let mut cold = Vessel::new(VesselId(0), "phase-sensitive input");
            cold.temperature = Kelvin(temperature);
            cold.deposit(
                SpeciesId::new("water"),
                Moles(1.234_567_891_234_568),
                Phase::Liquid,
            );
            cold.deposit(SpeciesId::new("NaCl"), Moles(0.017), Phase::Solid);
            if ice {
                cold.deposit(SpeciesId::new("water"), Moles(0.1), Phase::Solid);
            }
            let mut warm = Vessel::new(VesselId(1), "warm source");
            warm.temperature = Kelvin(298.1500375477956);
            warm.deposit(
                SpeciesId::new("water"),
                Moles(2.345678912345678),
                Phase::Liquid,
            );
            warm.deposit(SpeciesId::new("NaCl"), Moles(0.011), Phase::Solid);
            let pa = super::partition(&cold).unwrap();
            let pb = super::partition(&warm).unwrap();
            let direct = super::build_input(&cold, &pa, "wateq4f");
            let fields = |input: &str, field: &str| -> Vec<f64> {
                input
                    .lines()
                    .filter_map(|line| line.trim().strip_prefix(field))
                    .map(|value| value.trim().parse().unwrap())
                    .collect()
            };
            assert_eq!(
                fields(&direct, "temp "),
                vec![cold.temperature.to_celsius()]
            );
            assert_eq!(fields(&direct, "water "), vec![pa.kgw]);
            let mut combined = cold.clone();
            for portion in &warm.contents {
                combined.deposit(portion.species.clone(), portion.moles, portion.phase);
            }
            let merged = super::partition(&combined).unwrap();
            let mixed =
                super::build_mix_input(&cold, &pa, &warm, &pb, 1.0, 1.0, "wateq4f", &merged, false);
            assert_eq!(
                fields(&mixed, "temp "),
                vec![cold.temperature.to_celsius(), warm.temperature.to_celsius()]
            );
            assert_eq!(fields(&mixed, "water "), vec![pa.kgw, pb.kgw]);
            assert!(super::phase_input_precision(&cold));
            assert!(!super::phase_input_precision(&warm));
            // Receiver-only sensitivity must preserve both warm inputs too.
            let mut warm_combined = warm.clone();
            for portion in &warm.contents {
                warm_combined.deposit(portion.species.clone(), portion.moles, portion.phase);
            }
            let warm_merged = super::partition(&warm_combined).unwrap();
            let receiver_cold = super::build_mix_input(
                &warm,
                &pb,
                &warm,
                &pb,
                1.0,
                1.0,
                "wateq4f",
                &warm_merged,
                true,
            );
            assert_eq!(
                fields(&receiver_cold, "temp "),
                vec![warm.temperature.to_celsius(); 2]
            );
            assert_eq!(fields(&receiver_cold, "water "), vec![pb.kgw; 2]);
            let ordinary = super::build_mix_input(
                &warm,
                &pb,
                &warm,
                &pb,
                1.0,
                1.0,
                "wateq4f",
                &warm_merged,
                false,
            );
            assert_eq!(
                fields(&ordinary, "temp "),
                vec![
                    format!("{:.4}", warm.temperature.to_celsius())
                        .parse::<f64>()
                        .unwrap();
                    2
                ]
            );
            assert_eq!(fields(&ordinary, "water "), vec![pb.kgw; 2]);
        }
    }

    fn cache_entry(value: &str) -> super::CacheEntry {
        super::CacheEntry {
            key: "test-current-input\n    -activities H2O\n    -headings particle_molality\n"
                .into(),
            rows: rows(value),
            species: super::parse_species_distribution(REPORT),
            saturation: vec![],
            redox_adjusted: false,
            pe_undetermined: false,
            pe_authority: super::PeAuthority::Unwitnessed,
        }
    }

    #[test]
    fn current_cache_cannot_bypass_numeric_particle_validation() {
        let mut solver = super::PhreeqcEquilibrator::new().unwrap();
        for bad in ["NaN", "inf", "-1", "invalid"] {
            let mut entry = cache_entry("-0.1");
            entry.rows[1][1] = bad.into();
            assert_eq!(
                solver.import_cache(super::CacheData {
                    entries: vec![entry],
                    ..Default::default()
                }),
                0
            );
        }
        let mut entry = cache_entry("-0.1");
        entry.rows = vec![vec!["la_H2O".into()], vec!["-0.1".into()]];
        assert_eq!(
            solver.import_cache(super::CacheData {
                entries: vec![entry],
                ..Default::default()
            }),
            0
        );
    }

    #[test]
    fn imported_current_cache_normalizes_water_from_numerical_rows() {
        let mut solver = super::PhreeqcEquilibrator::new().unwrap();
        let activity = 0.950001234567_f64;
        let data = super::CacheData {
            entries: vec![cache_entry(&activity.log10().to_string())],
            ..Default::default()
        };
        assert_eq!(solver.import_cache(data), 1);
        let exported = solver.export_cache();
        let water = exported.entries[0]
            .species
            .iter()
            .find(|s| s.name == "H2O")
            .unwrap();
        assert!((water.activity - activity).abs() < 2e-15);
    }

    #[test]
    fn imported_current_cache_rejects_missing_or_invalid_numerical_activity() {
        let mut solver = super::PhreeqcEquilibrator::new().unwrap();
        for value in ["NaN", "-999", "999"] {
            assert_eq!(
                solver.import_cache(super::CacheData {
                    entries: vec![cache_entry(value)],
                    ..Default::default()
                }),
                0
            );
        }
        let mut entry = cache_entry("0");
        entry.rows = vec![];
        assert_eq!(
            solver.import_cache(super::CacheData {
                entries: vec![entry],
                ..Default::default()
            }),
            0
        );
    }

    #[test]
    fn missing_or_invalid_numerical_activity_refuses_instead_of_using_the_report() {
        for value in ["NaN", "inf", "-inf", "invalid", "999", "-999"] {
            assert!(
                numerical_species_distribution(REPORT, &rows(value)).is_err(),
                "{value}"
            );
        }
        for selected in [
            vec![],
            vec![vec!["la_H2O".into()]],
            vec![vec!["pH".into()], vec!["7".into()]],
            vec![vec!["la_H2O".into()], vec![]],
            vec![
                vec!["la_H2O".into(), "la_H2O".into()],
                vec!["0".into(), "0".into()],
            ],
        ] {
            assert!(numerical_species_distribution(REPORT, &selected).is_err());
        }
        assert!(numerical_species_distribution("", &rows("0")).is_err());
    }
}

#[cfg(test)]
mod oxidation_sum_tests {
    use super::{build_input, oxidation_sum, partition};
    use kerotakis_core::{Moles, Phase, SpeciesId, Vessel, VesselId};

    fn rows(header: &[&str], values: &[&str]) -> Vec<Vec<String>> {
        [header, values]
            .into_iter()
            .map(|row| row.iter().map(|s| (*s).to_string()).collect())
            .collect()
    }

    #[test]
    fn invalid_or_partial_native_ledgers_are_not_balances() {
        let columns = vec!["Fe(2)".into(), "Fe(3)".into()];
        for value in ["NaN", "inf", "-inf", "-0.001", "invalid", "1e308"] {
            assert_eq!(
                oxidation_sum(&rows(&["Fe(2)", "Fe(3)"], &[value, "0"]), &columns, 1.0),
                None,
                "{value}"
            );
        }
        for data in [
            vec![],
            vec![vec!["Fe(2)".into(), "Fe(3)".into()]],
            rows(&["pH"], &["7"]),
            rows(&["Fe(2)"], &["0.1"]),
            rows(&["Fe(2)", "Fe(3)"], &["0.1"]),
            rows(&["Fe(2)", "Fe(2)", "Fe(3)"], &["0.1", "0.2", "0.3"]),
        ] {
            assert_eq!(oxidation_sum(&data, &columns, 1.0), None, "{data:?}");
        }
        let data = rows(&["Fe(2)", "Fe(3)"], &["0.1", "0.2"]);
        for kg in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(oxidation_sum(&data, &columns, kg), None);
        }
        assert_eq!(oxidation_sum(&data, &[], 1.0), None);
        assert_eq!(
            oxidation_sum(&data, &["Fe(2)".into(), "Fe(2)".into()], 1.0),
            None
        );
        assert_eq!(
            oxidation_sum(&rows(&["Fe"], &["0.1"]), &["Fe".into()], 1.0),
            None
        );
    }

    #[test]
    fn valid_negative_oxidation_sum_and_zero_population_are_preserved() {
        let columns = vec!["S(-2)".into(), "S(6)".into()];
        let data = rows(&["S(-2)", "S(6)"], &["0.5", "0"]);
        assert_eq!(oxidation_sum(&data, &columns, 2.0), Some(-2.0));
        assert_eq!(
            oxidation_sum(&rows(&["S(-2)", "S(6)"], &["0", "0"]), &columns, 1.0),
            Some(0.0)
        );
    }

    #[test]
    fn equilibrium_input_is_independent_of_feed_order() {
        fn silver_chloride_feed(order: &[&str]) -> Vessel {
            let mut vessel = Vessel::new(VesselId(0), "feed order");
            vessel.deposit(SpeciesId::new("water"), Moles(16.65), Phase::Liquid);
            for species in order {
                vessel.deposit(SpeciesId::new(species), Moles(0.0012), Phase::Solid);
            }
            vessel
        }

        let forward = silver_chloride_feed(&["NaCl", "AgNO3"]);
        let reverse = silver_chloride_feed(&["AgNO3", "NaCl"]);
        let forward_problem = partition(&forward).expect("aqueous problem");
        let reverse_problem = partition(&reverse).expect("aqueous problem");
        assert_eq!(
            build_input(&forward, &forward_problem, "minteq.v4"),
            build_input(&reverse, &reverse_problem, "minteq.v4")
        );
    }
}

#[cfg(test)]
mod dataset_claim_tests {
    use super::{dataset_phrase, Locale};
    use kerotakis_core::Provenance;

    /// The recipe renders the sentence that used to be written out.
    ///
    /// `Provenance.dataset` is asserted verbatim by the dataset tests and
    /// filed verbatim by `tools/chemistry-audit`, so the English is a
    /// contract. These are the exact strings `dataset_name` built before
    /// it became a recipe.
    #[test]
    fn the_recipe_renders_the_english_it_replaced() {
        assert_eq!(
            dataset_phrase("wateq4f").render(Locale::EN),
            "wateq4f.dat plus USBM IC 9429 reference-temperature complexes, with the reviewed Sander HBr gas-uptake slice"
        );
        assert_eq!(
            dataset_phrase("minteq.v4").render(Locale::EN),
            "minteq.v4.dat plus reviewed lactate and USBM IC 9429 reference-temperature complexes, with the reviewed Sander HBr gas-uptake slice"
        );
        assert_eq!(
            dataset_phrase("pitzer").render(Locale::EN),
            "pitzer.dat, with the reviewed Sander HBr gas-uptake slice"
        );
    }

    /// The FILE comes back out of the sentence because it was put in a
    /// slot, not because the sentence begins with it.
    ///
    /// Both nestings, and the flat one: `dataset_file` descends into the
    /// nested clause for the two datasets this lab adds to, and reads the
    /// wrapper's own slot for the one it runs as vendored.
    #[test]
    fn the_file_name_survives_the_sentence_around_it() {
        for (tag, file) in [
            ("wateq4f", "wateq4f.dat"),
            ("minteq.v4", "minteq.v4.dat"),
            ("pitzer", "pitzer.dat"),
        ] {
            let provenance = Provenance::new(
                "PHREEQC (IPhreeqc, USGS)",
                dataset_phrase(tag),
                "model",
                Vec::new(),
                kerotakis_core::phrase::Phrase::bare("routing.test", "because"),
            );
            assert_eq!(provenance.dataset_file(), file, "{tag}");
        }
    }

    /// German gets the clauses and keeps the file name.
    #[test]
    fn german_translates_the_clauses_and_not_the_file() {
        let de = Locale::parse("de");
        let said = dataset_phrase("wateq4f").render(de);
        assert!(said.contains("wateq4f.dat"), "{said}");
        assert!(!said.contains("plus USBM"), "{said}");
        assert!(!said.contains("with the reviewed"), "{said}");
    }
}

#[cfg(test)]
mod routing_molality_tests {
    use super::{partition, potential_molality, Problem, MIN_SOLVENT_KG, WATER_MOLAR_MASS};
    use kerotakis_core::{Moles, Phase, SpeciesId, Vessel, VesselId};

    /// The estimate exactly as it stood before 2026-09-18: a fixed solute
    /// inventory over whatever solvent is left, with every solid counted
    /// as two ions per formula unit whatever the bench knows about it.
    ///
    /// Kept in the tests, not in the engine, so the two numbers can be put
    /// beside each other in the assertions below.
    fn unbounded_estimate(problem: &Problem) -> f64 {
        (problem.totals.iter().map(|(_, n)| n).sum::<f64>()
            + 2.0 * problem.phases.iter().map(|(_, n, _)| n).sum::<f64>()
            + 2.0
                * problem
                    .solid_solutions
                    .iter()
                    .map(|solid_solution| solid_solution.total_moles().0)
                    .sum::<f64>())
            / problem.kgw
    }

    fn estimate(vessel: &Vessel) -> (f64, f64, f64) {
        let problem = partition(vessel).expect("an aqueous problem");
        (
            problem.kgw,
            unbounded_estimate(&problem),
            potential_molality(&problem, vessel.temperature.0),
        )
    }

    /// The 2026-09-18 transcript, reduced to the two quantities the
    /// estimate actually reads: a lump of chalk, and the milligram of
    /// water a vessel has left after boiling dry.
    ///
    /// It printed *~71046.6 mol/kgw* one line above the solver's own
    /// *I = 0.0004 mol/kgw*, and three lines below chalk's own sentence
    /// saying it dissolves to 0.0013 g per 100 mL, "below anything a
    /// beaker would show". Those are two halves of one answer disagreeing
    /// by eight orders of magnitude about the same solid.
    #[test]
    fn a_beaker_boiled_dry_over_chalk_is_not_a_concentrated_solution() {
        let mut vessel = Vessel::new(VesselId(0), "boiled dry over chalk");
        // 0.68 mg of water — the transcript's own denominator, reached by
        // evaporation rather than by pouring.
        vessel.deposit(SpeciesId::new("water"), Moles(3.7502e-5), Phase::Liquid);
        vessel.deposit(SpeciesId::new("CaCO3"), Moles(0.024), Phase::Solid);

        let (kgw, before, after) = estimate(&vessel);
        eprintln!("boiled-dry chalk: kgw={kgw:.6e} before={before:.4} after={after:.6}");
        assert!(
            before > 50_000.0,
            "the defect reproduces: {before} mol/kgw over {kgw} kg of water"
        );
        assert!(
            after < 0.01,
            "and the estimate is now the same order as the solver's own ionic strength: {after}"
        );
        // Chalk contributes what a millilitre of water could hold and no
        // more: 0.0013 g/100 mL is about 1.3e-4 mol/kgw, doubled for two
        // ions per formula unit.
        assert!(
            (1e-4..1e-3).contains(&after),
            "the whole estimate is now chalk's saturation, not chalk's inventory: {after}"
        );
    }

    /// The case the pitzer route exists for is untouched — and it now
    /// reads a saturated brine rather than a dissolved mountain.
    ///
    /// Eight moles of salt in a kilogram of water is the vessel
    /// `Provenance::source_key`'s doc quotes at ~16.0 mol/kgw. That figure
    /// was the PESSIMISTIC reading: the registry had reviewed no
    /// solubility for halite, so the estimate counted every mole of the
    /// eight as if all of it could dissolve. Halite now carries the Earl
    /// of Berkeley's 1904 gravimetric figure, so the cap that already
    /// bounded chalk bounds this too, and the estimate is what a kilogram
    /// of water could actually hold: 6.13 mol/kgw, doubled for two ions
    /// per formula unit.
    ///
    /// THE ROUTING DECISION IS UNCHANGED AND THAT IS WHAT THIS TEST IS
    /// FOR. 12.26 is what the pitzer route exists for exactly as 16.0 was
    /// — an order of magnitude above the 1.0 where the Debye-Hückel
    /// datasets leave their validity domain.
    #[test]
    fn a_real_brine_still_reads_as_concentrated() {
        let mut vessel = Vessel::new(VesselId(0), "brine");
        vessel.deposit(SpeciesId::new("water"), Moles(55.51), Phase::Liquid);
        vessel.deposit(SpeciesId::new("NaCl"), Moles(8.0), Phase::Solid);

        let (kgw, before, after) = estimate(&vessel);
        eprintln!("brine: kgw={kgw:.6e} before={before:.4} after={after:.4}");
        assert!(
            (15.0..17.0).contains(&before),
            "the pessimistic reading is the ~16.0 mol/kgw the provenance doc quotes: {before}"
        );
        assert!(
            (12.0..13.0).contains(&after),
            "and the capped reading is what the water could hold: {after}"
        );
        assert!(
            after > 1.0,
            "either way it is routed as concentrated: {after}"
        );
    }

    /// And so is the millilitre probe `condense_supersaturated` documents
    /// — 0.1 mol of NaCl in exactly 1 mL — which is why the floor is one
    /// millilitre and not more.
    #[test]
    fn the_documented_millilitre_probe_is_unchanged() {
        let mut vessel = Vessel::new(VesselId(0), "one millilitre");
        // 1 mL of water, to the mole.
        vessel.deposit(
            SpeciesId::new("water"),
            Moles(1000.0 * MIN_SOLVENT_KG / WATER_MOLAR_MASS),
            Phase::Liquid,
        );
        vessel.deposit(SpeciesId::new("NaCl"), Moles(0.1), Phase::Solid);

        let (kgw, before, after) = estimate(&vessel);
        eprintln!("1 mL probe: kgw={kgw:.6e} before={before:.4} after={after:.4}");
        assert!(
            (kgw - MIN_SOLVENT_KG).abs() < 1e-6,
            "the probe really does sit on the floor: {kgw}"
        );
        // Halite's reviewed solubility arrived 2026-09-21, so the cap that
        // already bounded chalk bounds this probe too: a millilitre of
        // water holds 6.13e-3 mol of salt, which is 12.26 mol/kgw doubled
        // for two ions, against the 200 the uncapped inventory read. The
        // floor is still doing its job — what it must not do is let the
        // probe fall BELOW the concentrated route, and it does not.
        assert!(
            after > 1.0,
            "and it is still routed as concentrated: {after}"
        );
        assert!(
            after < before,
            "the cap binds where the floor does not: {before} vs {after}"
        );
    }

    /// The floor is what stops a vanishing solvent from turning a dilute
    /// beaker into a brine on paper. A millimole of dissolved salt is a
    /// millimole whether the water is a litre or a droplet; what changes
    /// is whether "per kilogram of water" is a statement about anything.
    #[test]
    fn the_solvent_floor_binds_only_below_a_millilitre() {
        let mut litre = Vessel::new(VesselId(0), "a litre");
        litre.deposit(SpeciesId::new("water"), Moles(55.51), Phase::Liquid);
        litre.deposit(SpeciesId::new("NaCl"), Moles(0.001), Phase::Solid);
        let (_, before, after) = estimate(&litre);
        assert!(
            (before - after).abs() < 1e-9,
            "a litre is far above the floor: {before} vs {after}"
        );

        let mut droplet = Vessel::new(VesselId(0), "a droplet");
        // A tenth of a millilitre, holding a fifth of a millimole of salt.
        droplet.deposit(SpeciesId::new("water"), Moles(0.005551), Phase::Liquid);
        droplet.deposit(SpeciesId::new("NaCl"), Moles(0.0002), Phase::Solid);
        let (kgw, before, after) = estimate(&droplet);
        eprintln!("droplet: kgw={kgw:.6e} before={before:.4} after={after:.4}");
        assert!(before > after, "the floor binds: {before} vs {after}");
        assert!(
            after < 1.0 && before > 1.0,
            "and this is the price: a genuinely concentrated droplet of a \
             tenth of a millilitre is routed as dilute — {before} becomes {after}"
        );
    }
}

// Frozen source-informed raw mixed-crystal readback contracts.
#[cfg(test)]
use kerotakis_core::VesselId;
#[cfg(test)]
#[path = "../tests/solid_solution_raw_readback/contracts_complete_columns.rs"]
mod solid_solution_raw_readback_contracts;

#[cfg(test)]
#[path = "../tests/solid_solution_phase_budget/contracts_closed_boundary.rs"]
mod solid_solution_raw_readback_contracts_budget;

#[cfg(test)]
#[path = "../tests/solid_solution_phase_budget/supplement_closed_boundary.rs"]
mod solid_solution_raw_readback_contracts_budget_supplement;

#[cfg(test)]
#[path = "../tests/solid_solution_phase_budget/cancellation.rs"]
mod solid_solution_raw_readback_contracts_cancellation;

#[cfg(test)]
#[path = "../tests/solid_solution_phase_budget/raw_carbon.rs"]
mod solid_solution_raw_readback_contracts_raw_carbon;

#[cfg(test)]
#[path = "../tests/solid_solution_phase_budget/external_boundaries.rs"]
mod solid_solution_raw_readback_contracts_external_boundaries;

#[cfg(test)]
#[path = "../tests/solid_solution_phase_budget/external_raw.rs"]
mod solid_solution_raw_readback_contracts_external_raw;

#[cfg(test)]
#[path = "../tests/solid_solution_phase_budget/refusal_atomicity.rs"]
mod solid_solution_raw_readback_contracts_refusal_atomicity;

#[cfg(test)]
mod finite_gas_temperature_serialization_tests {
    use super::*;

    #[test]
    fn warm_fractional_primary_and_mix_inputs_round_trip_supplied_solutes() {
        let make = |id, kgw: f64, salt| {
            let mut vessel = Vessel::new(kerotakis_core::VesselId(id), "warm input");
            vessel.temperature = Kelvin(298.5820854655798);
            vessel.deposit(
                SpeciesId::new("water"),
                Moles(kgw * 1000.0 / WATER_MOLAR_MASS),
                Phase::Liquid,
            );
            // The source starts with a complete dissolved salt pair. Solid
            // NaCl is posed as Halite, so it has no Na/Cl SOLUTION rows to
            // round-trip in this serialization control.
            vessel.deposit(SpeciesId::new("Na+"), Moles(salt), Phase::Aqueous);
            vessel.deposit(SpeciesId::new("Cl-"), Moles(salt), Phase::Aqueous);
            vessel
        };
        let a = make(0, 0.09979672112345678, 0.020000000000004334);
        let b = make(1, 0.08123456789123456, 0.01112345678901234);
        let pa = partition(&a).unwrap();
        let pb = partition(&b).unwrap();
        assert!(!phase_input_precision(&a) && !phase_input_precision(&b));
        let read = |input: &str, field: &str| -> f64 {
            input
                .lines()
                .find_map(|line| line.trim().strip_prefix(field))
                .unwrap()
                .trim()
                .parse()
                .unwrap()
        };
        for (vessel, problem, supplied) in [
            (&a, &pa, 0.020000000000004334),
            (&b, &pb, 0.01112345678901234),
        ] {
            let input = build_input(vessel, problem, "wateq4f");
            let water = read(&input, "water ");
            assert_eq!(water, problem.kgw);
            assert!((read(&input, "Na ") * water - supplied).abs() < 2e-14);
            assert!((read(&input, "Cl ") * water - supplied).abs() < 2e-14);
        }
        let mut merged = a.clone();
        for portion in &b.contents {
            merged.deposit(portion.species.clone(), portion.moles, portion.phase);
        }
        let pm = partition(&merged).unwrap();
        let mixed = build_mix_input(&a, &pa, &b, &pb, 1.0, 1.0, "wateq4f", &pm, false);
        for (number, problem, supplied) in [
            (1, &pa, 0.020000000000004334),
            (2, &pb, 0.01112345678901234),
        ] {
            let section = mixed
                .split(&format!("SOLUTION {number}\n"))
                .nth(1)
                .unwrap()
                .split("END")
                .next()
                .unwrap();
            let water = read(section, "water ");
            assert_eq!(water, problem.kgw);
            assert!((read(section, "Na ") * water - supplied).abs() < 2e-14);
            assert!((read(section, "Cl ") * water - supplied).abs() < 2e-14);
        }
    }

    #[test]
    fn finite_gas_input_round_trips_fractional_solvent_and_aqueous_carbon() {
        let kgw = 0.099699987654321;
        let aqueous_carbon = 0.00123456789;
        let gas_carbon = 0.02;
        let mut vessel = Vessel::new(kerotakis_core::VesselId(0), "finite carbon input");
        vessel.temperature = Kelvin(298.1500375477956);
        vessel.headspace = Headspace::Sealed {
            volume: kerotakis_core::Liters(0.1),
        };
        vessel.deposit(
            SpeciesId::new("water"),
            Moles(kgw * 1000.0 / WATER_MOLAR_MASS),
            Phase::Liquid,
        );
        vessel.deposit(
            SpeciesId::new("CO2(aq)"),
            Moles(aqueous_carbon),
            Phase::Aqueous,
        );
        vessel.deposit(SpeciesId::new("CO2"), Moles(gas_carbon), Phase::Gas);
        let problem = partition(&vessel).unwrap();
        assert!((problem.kgw - kgw).abs() < 1e-16);
        let input = build_input(&vessel, &problem, "wateq4f");
        let written = |prefix: &str| -> f64 {
            input
                .lines()
                .find_map(|line| line.trim().strip_prefix(prefix))
                .unwrap()
                .trim()
                .parse()
                .unwrap()
        };
        let input_aqueous = written("C ") * written("water ");
        let input_gas = written("-moles ");
        assert!(input.contains("GAS_PHASE_RAW 1"));
        assert!((written("-temperature ") - vessel.temperature.0).abs() < 5e-10);
        let target = aqueous_carbon + gas_carbon;
        // Each twelve-decimal scientific field has <=5e-13 relative
        // quantization. This bound covers both native initialization paths.
        let bound = 5e-12 * target;
        assert!((input_aqueous + input_gas - target).abs() < bound);
        let legacy_water: f64 = format!("{:.9}", problem.kgw).parse().unwrap();
        let legacy_error = written("C ") * legacy_water - aqueous_carbon;
        let predicted_error = aqueous_carbon * (legacy_water / problem.kgw - 1.0);
        assert!(
            legacy_error.abs() > 1e-12,
            "fixture must expose the old picomole-scale input error"
        );
        assert!((legacy_error - predicted_error).abs() < 1e-15);

        // The open route preserves the same physical carbon and water
        // without inheriting a finite gas phase from the closed fixture.
        let mut open = vessel.clone();
        open.headspace = Headspace::Open;
        open.contents.retain(|portion| portion.phase != Phase::Gas);
        let open_problem = partition(&open).unwrap();
        let open_input = build_input(&open, &open_problem, "wateq4f");
        assert!(!open_input.contains("GAS_PHASE_RAW 1"));
        let open_written = |prefix: &str| -> f64 {
            open_input
                .lines()
                .find_map(|line| line.trim().strip_prefix(prefix))
                .unwrap()
                .trim()
                .parse()
                .unwrap()
        };
        assert_eq!(open_written("water "), open_problem.kgw);
        assert!((open_written("C ") * open_written("water ") - aqueous_carbon).abs() < 1e-14);
    }

    #[test]
    fn gas_initializer_round_trips_owned_moles_at_recorded_fractional_temperatures() {
        for temperature in [298.1500375477956, 298.5820854655798, 298.14965445166615] {
            let mut vessel = Vessel::new(kerotakis_core::VesselId(0), "finite gas input");
            vessel.temperature = Kelvin(temperature);
            vessel.headspace = Headspace::Sealed {
                volume: kerotakis_core::Liters(0.1),
            };
            vessel.contents.push(Portion {
                species: SpeciesId::new("water"),
                moles: Moles(5.55),
                phase: Phase::Liquid,
            });
            vessel.contents.push(Portion {
                species: SpeciesId::new("CO2"),
                moles: Moles(0.02),
                phase: Phase::Gas,
            });
            let problem = partition(&vessel).unwrap();
            let input = build_input(&vessel, &problem, "wateq4f");
            let written_kelvin: f64 = input
                .lines()
                .find_map(|line| line.trim().strip_prefix("-temperature "))
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            let initialized: f64 = input
                .lines()
                .find_map(|line| line.trim().strip_prefix("-moles "))
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            assert!((written_kelvin - temperature).abs() < 5e-10);
            assert!(
                (initialized - 0.02).abs() < 1e-14,
                "T={temperature}: {initialized}"
            );
        }
    }
}

#[cfg(test)]
mod comparison_phase_inventory_tests {
    use super::*;
    use kerotakis_core::VesselId;

    fn water_problem() -> Problem {
        let mut vessel = Vessel::new(VesselId(0), "comparison inventory");
        vessel.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        partition(&vessel).expect("liquid water supplies an aqueous problem")
    }

    #[test]
    fn unavailable_positive_solids_refuse_instead_of_disappearing() {
        let mut problem = water_problem();
        problem.phases = vec![("UnreviewedFiniteSolid".into(), 0.25, 0.0)];
        assert_eq!(
            comparison_problem(&problem, "wateq4f")
                .err()
                .expect("must refuse"),
            vec!["UnreviewedFiniteSolid".to_string()]
        );
        // Even an amount below narrative reporting floors is supplied matter.
        problem.phases[0].1 = 1e-15;
        assert!(comparison_problem(&problem, "wateq4f").is_err());
    }

    #[test]
    fn unavailable_zero_inventory_candidates_do_not_refuse_the_comparison() {
        let mut problem = water_problem();
        problem.phases = vec![("UnreviewedFiniteSolid".into(), 0.0, 0.0)];
        let scoped = comparison_problem(&problem, "wateq4f").unwrap();
        assert!(scoped.phases.is_empty());
        assert_eq!(scoped.kgw, problem.kgw);
        assert_eq!(scoped.totals, problem.totals);
    }

    #[test]
    fn foreign_solid_is_not_admitted_into_a_typed_surface_comparison() {
        use kerotakis_core::{Grams, SurfaceModel};
        let mut problem = water_problem();
        problem.phases = vec![("Fe(OH)2".into(), 0.01, 0.0)];
        assert!(comparison_problem(&problem, "wateq4f").is_ok());
        problem.surfaces.push(SurfaceSites {
            label: "finite HFO".into(),
            model: SurfaceModel::HydrousFerricOxide,
            mass: Grams(0.09),
            specific_area_m2_per_g: 600.0,
            strong_capacity: Moles(5e-6),
            weak_capacity: Moles(2e-4),
            occupancy: Vec::new(),
            water_release: Moles(0.0),
        });
        assert_eq!(
            comparison_problem(&problem, "wateq4f")
                .err()
                .expect("supplied phase must be refused"),
            vec!["Fe(OH)2"]
        );
        problem.phases[0].1 = 0.0;
        assert!(comparison_problem(&problem, "wateq4f")
            .unwrap()
            .phases
            .is_empty());
    }

    #[test]
    fn foreign_solid_is_not_admitted_into_a_coupled_redox_comparison() {
        let mut problem = water_problem();
        problem.phases = vec![("Fe(OH)2".into(), 0.01, 0.0)];
        problem.totals = vec![("Fe(2)".into(), 0.001), ("Mn(7)".into(), 0.001)];
        assert!(redox_coupling(&problem, "wateq4f").is_some());
        assert_eq!(
            comparison_problem(&problem, "wateq4f")
                .err()
                .expect("supplied phase must be refused"),
            vec!["Fe(OH)2"]
        );
    }

    #[test]
    fn an_oxyanion_primary_master_is_pinned_in_its_added_state() {
        // minteq.v4: Cr's primary master is CrO4-2 (= Cr(6)); the other
        // states are written against it with water and protons.
        let block = fast_redox_pin_block(&[("Cr(6)".to_string(), 1e-4)], "minteq.v4");
        assert!(
            block.contains("CrO4-2 + 6 H+ + 3 e- = Cr(OH)2+ + 2 H2O\n        log_k -150"),
            "{block}"
        );
        assert!(
            block.contains("CrO4-2 + 8 H+ + 4 e- = Cr+2 + 4 H2O\n        log_k -200"),
            "{block}"
        );
        // A cation primary keeps its old equations exactly.
        assert_eq!(
            pin_equation("Mn", 2, "Mn+2", 7, "MnO4-").as_deref(),
            Some("Mn+2 + 4 H2O = MnO4- + 8 H+ + 5 e-")
        );
        assert_eq!(
            pin_equation("Fe", 2, "Fe+2", 3, "Fe+3").as_deref(),
            Some("Fe+2 = Fe+3 + 1 e-")
        );
    }

    #[test]
    fn supplied_phase_states_inform_pinning_without_becoming_dissolved_totals() {
        let mut problem = water_problem();
        problem.phases = vec![("Fe(OH)2".into(), 0.01, 0.0)];
        let analytical = problem.totals.clone();
        let states = phase_inclusive_totals(&problem);
        assert!(states
            .iter()
            .any(|(element, amount)| element == "Fe(2)" && (*amount - 0.01).abs() < 1e-12));
        assert!(!fast_redox_pin_block(&states, "wateq4f").is_empty());
        assert_eq!(
            problem.totals, analytical,
            "solid inventory must not be double counted"
        );
        problem.phases[0].1 = 0.0;
        assert_eq!(phase_inclusive_totals(&problem), analytical);
    }

    #[test]
    fn redox_partner_in_positive_solid_keeps_native_only_admission() {
        let mut problem = water_problem();
        problem.phases = vec![("Fe(OH)2".into(), 0.01, 0.0)];
        problem.totals = vec![("Mn(7)".into(), 0.001)];
        assert!(redox_coupling(&problem, "wateq4f").is_none());
        assert!(redox_coupling_totals(&phase_inclusive_totals(&problem), "wateq4f").is_some());
        assert!(comparison_problem(&problem, "wateq4f").is_err());
    }

    #[test]
    fn reviewed_phase_mappings_preserve_supplied_inventory() {
        let tag = "wateq4f";
        let phase = derived::candidate_phases()
            .iter()
            .find(|phase| {
                !derived::index_for(tag).has_phase(&phase.name)
                    && posed_phase(&phase.name, tag).is_some()
            })
            .expect("a reviewed non-native phase exercises the old retain defect");
        let mut problem = water_problem();
        problem.phases = vec![(phase.name.clone(), 0.002, 0.0)];
        let scoped = comparison_problem(&problem, tag).unwrap();
        assert_eq!(scoped.phases.len(), 1);
        assert_eq!(scoped.phases[0].0, posed_phase(&phase.name, tag).unwrap());
        assert_eq!(scoped.phases[0].1, 0.002);
        assert_eq!(scoped.phases[0].2, 0.0);
    }
}

#[cfg(test)]
mod finite_ammonia_admission_diagnostics {
    use super::*;

    #[test]
    fn ammonia_phase_and_reduced_nitrogen_admission_match_the_actual_database() {
        // minteq.v4 carries the wateq4f Henry phase verbatim, so a sealed
        // ammonium + acetate vessel on the ligand route is solvable.
        let minteq = &derived::index_for("minteq.v4").phases["NH3(g)"];
        let wateq = &derived::index_for("wateq4f").phases["NH3(g)"];
        assert_eq!(minteq.log_k, wateq.log_k);
        assert_eq!(minteq.delta_h_kj, wateq.delta_h_kj);
        for phase in [Phase::Aqueous, Phase::Gas] {
            let mut v = Vessel::new(kerotakis_core::VesselId(0), "beaker");
            v.headspace = Headspace::Sealed {
                volume: kerotakis_core::Liters(0.35),
            };
            v.deposit(SpeciesId::new("water"), Moles(3.87), Phase::Liquid);
            v.deposit(SpeciesId::new("NH3"), Moles(0.0008), phase);
            let problem = partition(&v).unwrap();
            assert!(
                problem.elements.iter().any(|element| element == "N(-3)"),
                "phase {phase:?}, role {:?}, elements {:?}",
                derived::role("NH3"),
                problem.elements
            );
            assert!(
                problem.gases.iter().any(|(name, _, _)| name == "NH3(g)"),
                "phase {phase:?}, gases {:?}",
                problem.gases
            );
        }
    }
}

#[cfg(test)]
mod crystal_diagnostic_amount_contract {
    #[test]
    fn invalid_crystal_amount_is_not_misreported_as_solvent_mass() {
        for value in [-1.0, f64::NAN, f64::INFINITY] {
            let error = super::checked_crystal_sum(&[value], "crystal-diagnostic-fixture")
                .expect_err("the actual checked amount reduction must refuse invalid amounts");
            assert_eq!(
                error.owned_reason().unwrap().key,
                "solver-reason.aqueous.crystal-amount-invalid"
            );
            assert_eq!(
                error.to_string(),
                format!("phreeqc-aqueous could not solve this state: mixed-crystal ownership: crystal-diagnostic-fixture: invalid amount {value}")
            );
        }
    }
}

#[cfg(test)]
mod sulfur_dioxide_boundary_tests {
    use super::*;
    use kerotakis_core::VesselId;

    fn problem(gases: Vec<(String, String, f64)>) -> Problem {
        Problem {
            kgw: 0.1,
            solvent_only: false,
            clock_co2_applied_mol: 0.0,
            h2s_parcel_applied_mol: 0.0,
            nh3_parcel_applied_mol: 0.0,
            totals: vec![("Sulfite".into(), 1e-3)],
            phases: vec![],
            gases,
            external_gases: vec![],
            surfaces: vec![],
            exchanges: vec![],
            solid_solutions: vec![],
            elements: vec!["Sulfite".into()],
        }
    }

    fn reason_key(event: &Event) -> Option<&str> {
        match event {
            Event::NotYetModeled {
                reason: Some(reason),
                ..
            } => Some(reason.key.as_str()),
            _ => None,
        }
    }

    #[test]
    fn coupled_so2_headspace_emits_the_typed_learner_note() {
        let vessel = Vessel::new(VesselId(0), "sealed");
        let coupled = problem(vec![("SO2(g)".into(), "SO2".into(), 0.0)]);
        let event = sulfur_dioxide_headspace_boundary(&vessel, &coupled)
            .expect("a coupled SO2(g) headspace must carry its boundary note");
        assert_eq!(reason_key(&event), Some("not-modeled.so2-finite-headspace"));
        // HBr's note is not borrowed for SO2, and vice versa.
        assert!(reactive_gas_boundary(&vessel, &coupled).is_none());
        let english = match &event {
            Event::NotYetModeled { what, .. } => what.clone(),
            _ => unreachable!(),
        };
        assert!(english.contains("Goldberg and Parker"), "{english}");
        assert!(!english.contains("{temperature}"), "{english}");
    }

    #[test]
    fn no_so2_gas_component_means_no_note() {
        let vessel = Vessel::new(VesselId(0), "open");
        assert!(sulfur_dioxide_headspace_boundary(&vessel, &problem(vec![])).is_none());
        let co2 = problem(vec![("CO2(g)".into(), "CO2".into(), 0.0)]);
        assert!(sulfur_dioxide_headspace_boundary(&vessel, &co2).is_none());
    }
}

#[cfg(test)]
mod frozen_state_tests {
    use super::*;

    #[test]
    fn an_unregistered_state_of_a_frozen_element_returns_to_its_posed_state() {
        let co2 = "Co(2)".to_string();
        let inputs = [(&co2, 0.01)];
        assert!(derived::booking_ion("Co(2)").is_some());
        assert!(derived::booking_ion("Co(3)").is_none());
        assert_eq!(
            frozen_state("Co", "Co(3)", &inputs),
            Some(FrozenStateReason::UnregisteredStateOfFrozenElement)
        );
        // The posed state itself is booked, never frozen.
        assert_eq!(frozen_state("Co", "Co(2)", &inputs), None);
    }

    #[test]
    fn a_fed_or_fast_or_unposed_state_is_not_frozen() {
        // Co(III) that was itself fed in has nowhere to return to: it still
        // refuses through ReadbackUnrepresented rather than being relabelled.
        let co3 = "Co(3)".to_string();
        assert_eq!(frozen_state("Co", "Co(3)", &[(&co3, 0.01)]), None);
        // Nothing posed at all: no state to return the share to.
        assert_eq!(frozen_state("Co", "Co(3)", &[]), None);
        // FAST_REDOX elements keep their own rule (coupled or uncoupled).
        let mn2 = "Mn(2)".to_string();
        assert_eq!(frozen_state("Mn", "Mn(6)", &[(&mn2, 0.01)]), None);
    }
}

#[cfg(test)]
mod activity_route_caveat_tests {
    use super::{
        activity_route_ceiling_caveat, replay_answer_in_domain, replay_route_reviewed,
        replay_transition_reviewed,
    };
    use kerotakis_core::Phrase;

    #[test]
    fn replay_accepts_sit_like_the_reviewed_routes() {
        for tag in ["wateq4f", "pitzer", "sit"] {
            assert!(replay_route_reviewed(tag), "{tag}");
            assert!(
                crate::native_namespace::fingerprint(tag).is_ok(),
                "{tag} replay binds its exact database fingerprint"
            );
        }
        assert!(replay_transition_reviewed("wateq4f", "sit"));
        assert!(replay_transition_reviewed("sit", "wateq4f"));
        assert!(replay_transition_reviewed("pitzer", "wateq4f"));
        assert!(!replay_transition_reviewed("sit", "sit"));
    }

    #[test]
    fn replay_stays_refused_for_unknown_and_unreviewed_names() {
        for tag in ["minteq.v4", "llnl", "SIT", "sit.dat", "", "phreeqc"] {
            assert!(!replay_route_reviewed(tag), "{tag}");
            assert!(!replay_transition_reviewed("wateq4f", tag), "{tag}");
            assert!(!replay_transition_reviewed(tag, "sit"), "{tag}");
            assert!(!replay_answer_in_domain(tag, Some(0.1)), "{tag}");
        }
    }

    #[test]
    fn replay_domains_are_unchanged_and_sit_needs_a_finite_answer() {
        assert!(replay_answer_in_domain("wateq4f", Some(0.9)));
        assert!(!replay_answer_in_domain("wateq4f", Some(1.1)));
        assert!(replay_answer_in_domain("pitzer", Some(6.0)));
        assert!(replay_answer_in_domain("sit", Some(3.0)));
        // Above the SIT ceiling the replay is kept (with the caveat).
        assert!(replay_answer_in_domain("sit", Some(5.0)));
        for tag in ["wateq4f", "pitzer", "sit"] {
            assert!(!replay_answer_in_domain(tag, None), "{tag}");
            assert!(!replay_answer_in_domain(tag, Some(f64::NAN)), "{tag}");
            assert!(!replay_answer_in_domain(tag, Some(-0.1)), "{tag}");
        }
    }

    #[test]
    fn the_ceiling_caveat_names_the_route_and_its_ceiling() {
        let route = crate::activity_routes::route_for_db("sit").expect("sit row");
        let caveat = activity_route_ceiling_caveat(Phrase::bare("routing.x", "x"), route, 6.0);
        assert_eq!(caveat.key, "routing.activity-route-above-validity-ceiling");
        let text = format!("{caveat:?}");
        assert!(text.contains("sit.dat"), "{text}");
        assert!(text.contains("\"3.5\""), "{text}");
        assert!(text.contains("\"6.0\""), "{text}");
        assert!(!text.contains("Debye"), "{text}");
    }

    /// 1.5 mol CoCl2 in a kilogram of water: routed to sit.dat, the
    /// concentrated-load caveat is the SIT one, never the Debye-Hueckel
    /// fallback, and the estimated I of ~4.5 mol/kgw is above the row's
    /// 3.5 ceiling, so the ceiling caveat is present too.
    #[cfg(feature = "engine")]
    #[test]
    fn concentrated_cobalt_chloride_on_sit_gets_sit_caveats() {
        use kerotakis_core::{Moles, Phase, SpeciesId, Vessel, VesselId};
        let solver = super::PhreeqcEquilibrator::new().expect("engine");
        let mut vessel = Vessel::new(VesselId(0), "concentrated CoCl2");
        vessel.deposit(SpeciesId::new("water"), Moles(55.51), Phase::Liquid);
        vessel.deposit(SpeciesId::new("CoCl2"), Moles(1.5), Phase::Solid);
        let setup = solver
            .setup_problem(&vessel, None)
            .expect("set up")
            .expect("an aqueous problem");
        assert_eq!(setup.db_tag, "sit");
        let text = format!("{:?}", setup.routing);
        assert!(text.contains("routing.specific-ion-interaction"), "{text}");
        assert!(!text.contains("routing.activity-model-fallback"), "{text}");
        assert!(
            !text.contains("routing.crystallisation-outside-activity-domain"),
            "{text}"
        );
        assert!(!text.contains("Debye-Hueckel, up to 1 mol/kgw"), "{text}");
        assert!(
            text.contains("routing.activity-route-above-validity-ceiling"),
            "{text}"
        );
    }

    /// The non-SIT caveats are unchanged: a concentrated load the Pitzer
    /// route cannot carry (wateq4f, no activity route) still says
    /// activity-model fallback, and gets no SIT clause.
    #[cfg(feature = "engine")]
    #[test]
    fn concentrated_non_sit_route_keeps_the_fallback_caveat() {
        use kerotakis_core::{Moles, Phase, SpeciesId, Vessel, VesselId};
        let solver = super::PhreeqcEquilibrator::new().expect("engine");
        let mut vessel = Vessel::new(VesselId(0), "concentrated copper sulfate");
        vessel.deposit(SpeciesId::new("water"), Moles(55.51), Phase::Liquid);
        vessel.deposit(SpeciesId::new("CuSO4"), Moles(1.0), Phase::Solid);
        let setup = solver
            .setup_problem(&vessel, None)
            .expect("set up")
            .expect("an aqueous problem");
        assert_ne!(setup.db_tag, "pitzer");
        assert_ne!(setup.db_tag, "sit");
        let text = format!("{:?}", setup.routing);
        assert!(text.contains("routing.activity-model-fallback"), "{text}");
        assert!(!text.contains("specific-ion-interaction"), "{text}");
        assert!(!text.contains("above-validity-ceiling"), "{text}");
    }
}

#[cfg(test)]
mod water_inert_oxidant_tests {
    use super::{
        redox_coupling_totals, water_inert_ceiling, water_oxidation_hold_block,
        WATER_OXIDATION_PE_CEILING,
    };

    fn totals(rows: &[(&str, f64)]) -> Vec<(String, f64)> {
        rows.iter().map(|(k, n)| (k.to_string(), *n)).collect()
    }

    #[test]
    fn permanganate_lifts_the_search_above_the_water_ceiling() {
        let coupling =
            redox_coupling_totals(&totals(&[("Fe", 2.5e-3), ("Mn(7)", 6e-4)]), "wateq4f")
                .expect("iron(II) and permanganate couple");
        let top = coupling
            .water_inert_ceiling
            .expect("permanganate is water-inert");
        // 1.507 V is pe 25.47; the margin puts the top four above it.
        assert!((top - (1.507 / 0.059_16 + 4.0)).abs() < 1e-9, "{top}");
        assert!(top > WATER_OXIDATION_PE_CEILING);
        assert!(!water_oxidation_hold_block("wateq4f").is_empty());
    }

    #[test]
    fn dichromate_is_a_row_of_the_same_rule() {
        let top = water_inert_ceiling(&totals(&[("Fe", 1e-3), ("Cr(6)", 1e-4)]), &["Fe", "Cr"])
            .expect("dichromate is water-inert");
        assert!((top - (1.36 / 0.059_16 + 4.0)).abs() < 1e-9, "{top}");
    }

    #[test]
    fn an_unlisted_or_reduced_state_keeps_the_water_ceiling() {
        // Manganate disproportionates in acid and Mn(II) is no oxidant:
        // neither may carry the search above the stability field of water.
        for rows in [
            &[("Fe", 1e-3), ("Mn(6)", 1e-4)][..],
            &[("Fe(3)", 1e-3), ("Mn(2)", 1e-4)][..],
            &[("Fe", 1e-3), ("Cu", 1e-4)][..],
        ] {
            assert_eq!(
                water_inert_ceiling(&totals(rows), &["Fe", "Mn", "Cu"]),
                None,
                "{rows:?}"
            );
        }
        // An exhausted permanganate total is no excess either.
        assert_eq!(
            water_inert_ceiling(&totals(&[("Fe", 1e-3), ("Mn(7)", 0.0)]), &["Fe", "Mn"]),
            None
        );
        // Nor does it count for an element outside the coupled set.
        assert_eq!(
            water_inert_ceiling(&totals(&[("Mn(7)", 1e-4)]), &["Fe"]),
            None
        );
    }
}

#[cfg(all(test, feature = "engine"))]
mod redefined_instance_tests {
    use super::{species_redefinitions, PhreeqcEquilibrator, REDEFINED_INSTANCES};

    fn input(definitions: &str) -> String {
        format!(
            "{definitions}SOLUTION 1\n    pH 5\n    pe 4\n    Fe(2) 1e-3\n    Fe(3) 1e-6\n    Cl 3e-3 charge\n\
             EQUILIBRIUM_PHASES 1\n    Gypsum 0 0\n\
             SELECTED_OUTPUT\n    -reset false\n    -high_precision true\n    -totals Fe(2) Fe(3)\nEND\n"
        )
    }

    /// Iron held in two states is not pinned. A solve before it, whose iron
    /// was, must not turn its iron(III) into iron(II).
    #[test]
    fn an_answer_does_not_depend_on_what_was_pinned_before() {
        let iron = input("SOLUTION_SPECIES\n    Fe+2 = Fe+3 + 1 e-\n        log_k -50\n");
        let manganese = input("SOLUTION_SPECIES\n    Mn+2 = Mn+3 + 1 e-\n        log_k -50\n");
        let ferric = |solver: &mut PhreeqcEquilibrator, input: &str| -> f64 {
            let out = solver.run_raw("wateq4f", input).expect("solves");
            let column = out.selected[0].iter().position(|h| h == "Fe(3)").unwrap();
            out.selected.last().unwrap()[column].parse().unwrap()
        };
        let mut fresh = PhreeqcEquilibrator::new().unwrap();
        let alone = ferric(&mut fresh, &manganese);
        assert!(alone > 1e-9, "{alone}");
        let mut used = PhreeqcEquilibrator::new().unwrap();
        let pinned = ferric(&mut used, &iron);
        assert!(pinned < 1e-20, "{pinned}");
        assert_eq!(ferric(&mut used, &manganese), alone);
        assert_eq!(used.redefined.len(), 2);
        assert!(used.redefined.len() <= REDEFINED_INSTANCES);
    }

    #[test]
    fn only_species_definitions_choose_the_instance() {
        let plain = "PHASES\nX\n    NaCl = Na+ + Cl-\nSOLUTION 1\n    Na 1\n";
        assert_eq!(species_redefinitions(plain), "");
        let twice =
            "SOLUTION_SPECIES\n    a\n        b\nPHASES\n    c\nSOLUTION_SPECIES\n    d\nEND\n";
        assert_eq!(species_redefinitions(twice), "a\nb\nd\n");
    }
}
