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
    fn water_activity_from_the_cold_pitzer_row_replays_bit_for_bit() {
        let precise = numerical_species_distribution(REPORT, &rows("-9.732469506761e-03"))
            .expect("water activity before the second ice split");
        let water = precise.iter().find(|s| s.name == "H2O").unwrap();
        assert_eq!(water.activity.to_bits(), 4_606_982_813_824_157_564);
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
    fn bubble_target_ignores_roundoff_but_resolves_a_pressure_change() {
        let mut vessel = Vessel::new(VesselId(0), "open glass");
        vessel.deposit(SpeciesId::new("water"), Moles(55.51), Phase::Liquid);
        let target = super::effervescence_log_partial_pressure(&vessel);
        let pressure = kerotakis_core::gas_boundary::bubble_pressure_atm(&vessel);
        assert!((10_f64.powf(target) / pressure - 1.0).abs() < 1.2e-12);
        vessel.pressure.0 += 1e-10;
        assert_eq!(super::effervescence_log_partial_pressure(&vessel), target);
        vessel.pressure.0 += 1e-3;
        assert!(super::effervescence_log_partial_pressure(&vessel) > target);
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
        for tag in ["wateq4f", "minteq.v4", "pitzer", "sit"] {
            assert!(replay_route_reviewed(tag), "{tag}");
            assert!(
                crate::native_namespace::fingerprint(tag).is_ok(),
                "{tag} replay binds its exact database fingerprint"
            );
        }
        assert!(replay_transition_reviewed("wateq4f", "sit"));
        assert!(replay_transition_reviewed("sit", "wateq4f"));
        assert!(replay_transition_reviewed("pitzer", "wateq4f"));
        assert!(replay_transition_reviewed("pitzer", "minteq.v4"));
        assert!(replay_transition_reviewed("minteq.v4", "pitzer"));
        assert!(!replay_transition_reviewed("sit", "sit"));
    }

    #[test]
    fn replay_stays_refused_for_unknown_and_unreviewed_names() {
        for tag in ["llnl", "SIT", "sit.dat", "", "phreeqc"] {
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
        assert!(replay_answer_in_domain("minteq.v4", Some(0.9)));
        assert!(!replay_answer_in_domain("minteq.v4", Some(1.1)));
        assert!(replay_answer_in_domain("pitzer", Some(6.0)));
        assert!(replay_answer_in_domain("sit", Some(3.0)));
        // Above the SIT ceiling the replay is kept (with the caveat).
        assert!(replay_answer_in_domain("sit", Some(5.0)));
        for tag in ["wateq4f", "minteq.v4", "pitzer", "sit"] {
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

#[cfg(test)]
mod uncoupled_redox_report_tests {
    use super::*;

    #[test]
    fn units_of_their_own_carry_the_oxidation_state_of_their_formula() {
        for (unit, element, atoms, oxidation) in [
            ("Thiosulfate", "S", 2.0, 2),
            ("Iodate", "I", 1.0, 5),
            ("Chlorate", "Cl", 1.0, 5),
            ("Perchlorate", "Cl", 1.0, 7),
            ("Hypochlorite", "Cl", 1.0, 1),
        ] {
            assert_eq!(
                oxyanion_unit(unit),
                Some((element.to_string(), atoms, oxidation)),
                "{unit}"
            );
        }
        for not_a_unit in ["S(6)", "Cl", "Na", "Thiocyanate", "Acetate"] {
            assert_eq!(oxyanion_unit(not_a_unit), None, "{not_a_unit}");
        }
    }

    fn state(element: &str, oxidation: i32, molality: f64) -> kerotakis_core::RedoxState {
        kerotakis_core::RedoxState {
            element: element.to_string(),
            oxidation,
            molality,
        }
    }

    /// C1R-2: acidified dichromate with peroxide, no redox coupling posed.
    /// The solver put all chromium in Cr(3); the inventory books it as the
    /// chromate it was added as. The report must agree with the booking.
    #[test]
    fn uncoupled_chromium_reports_the_booked_state_not_the_solver_split() {
        let totals = vec![
            ("Cr(6)".to_string(), 1.36e-4),
            ("K".to_string(), 1.36e-4),
            ("S(6)".to_string(), 3.0e-3),
        ];
        let mut redox = vec![
            state("Cr", 3, 0.0438),
            state("Cr", 6, 1.0e-9),
            state("S", 6, 0.97),
        ];
        pin_uncoupled_fast_redox(&totals, false, &mut redox);
        let chromium: Vec<_> = redox.iter().filter(|s| s.element == "Cr").collect();
        assert_eq!(chromium.len(), 1);
        assert_eq!(chromium[0].oxidation, 6);
        assert!((chromium[0].molality - (0.0438 + 1.0e-9)).abs() < 1e-15);
        // Non-FAST_REDOX elements keep the solver's split.
        assert!(redox.iter().any(|s| s.element == "S" && s.oxidation == 6));
    }

    #[test]
    fn coupled_or_untagged_chromium_keeps_the_solver_split() {
        let solver = vec![state("Cr", 3, 0.04), state("Cr", 6, 0.001)];
        let mut coupled = solver.clone();
        pin_uncoupled_fast_redox(&[("Cr(6)".to_string(), 1e-4)], true, &mut coupled);
        assert_eq!(coupled, solver);
        let mut untagged = solver.clone();
        pin_uncoupled_fast_redox(&[("Cr".to_string(), 1e-4)], false, &mut untagged);
        assert_eq!(untagged, solver);
    }

    #[test]
    fn mixed_posed_iron_is_split_in_the_posed_proportions() {
        let totals = vec![("Fe(2)".to_string(), 3.0e-4), ("Fe(3)".to_string(), 1.0e-4)];
        let mut redox = vec![state("Fe", 3, 0.004)];
        pin_uncoupled_fast_redox(&totals, false, &mut redox);
        let ferrous = redox.iter().find(|s| s.oxidation == 2).unwrap().molality;
        let ferric = redox.iter().find(|s| s.oxidation == 3).unwrap().molality;
        assert!((ferrous - 0.003).abs() < 1e-15);
        assert!((ferric - 0.001).abs() < 1e-15);
    }
}

#[cfg(test)]
mod pe_authority_tests {
    use super::*;
    use kerotakis_core::{Liters, VesselId};

    fn ammonia_state(sealed: bool) -> Vessel {
        let mut vessel = Vessel::new(VesselId(0), "one reduced-nitrogen state");
        vessel.deposit(
            SpeciesId::new("water"),
            Moles(3.873_993_893_977_241_6),
            Phase::Liquid,
        );
        vessel.deposit(SpeciesId::new("NH4+"), Moles(0.00008), Phase::Aqueous);
        vessel.deposit(SpeciesId::new("Cl-"), Moles(0.00008), Phase::Aqueous);
        if sealed {
            vessel.headspace = Headspace::Sealed {
                volume: Liters(0.035),
            };
            vessel.deposit(SpeciesId::new("N2"), Moles(0.00113), Phase::Gas);
            vessel.deposit(SpeciesId::new("O2"), Moles(0.0003), Phase::Gas);
        }
        vessel
    }

    #[test]
    fn only_the_actual_open_oxygen_input_or_paid_coupled_root_witnesses_pe() {
        let open = ammonia_state(false);
        let sealed = ammonia_state(true);
        let open_problem = partition(&open).expect("represented aqueous ammonia");
        let sealed_problem = partition(&sealed).expect("represented finite ammonia gas");
        assert!(redox_coupling(&open_problem, "wateq4f").is_none());
        assert!(redox_coupling(&sealed_problem, "wateq4f").is_none());
        let open_input = build_input(&open, &open_problem, "wateq4f");
        let sealed_input = build_input(&sealed, &sealed_problem, "wateq4f");
        assert_eq!(
            current_pe_authority(
                PeAuthority::Unwitnessed,
                false,
                false,
                &open,
                "wateq4f",
                &open_input
            ),
            PeAuthority::OpenOxygen
        );
        assert_eq!(
            current_pe_authority(
                PeAuthority::Unwitnessed,
                false,
                false,
                &sealed,
                "wateq4f",
                &sealed_input
            ),
            PeAuthority::Unwitnessed,
            "finite inert O2 gas cannot stand in for the open pe input"
        );
        assert_eq!(
            current_pe_authority(
                PeAuthority::OpenOxygen,
                false,
                false,
                &sealed,
                "wateq4f",
                &sealed_input
            ),
            PeAuthority::Unwitnessed,
            "a cached open marker cannot change the current sealed pose"
        );
        assert_eq!(
            current_pe_authority(
                PeAuthority::Unwitnessed,
                false,
                false,
                &open,
                "pitzer",
                &open_input
            ),
            PeAuthority::Unwitnessed,
            "a dataset without atmospheric O2 cannot borrow another route's input"
        );
        assert_eq!(
            current_pe_authority(
                PeAuthority::CoupledRoot,
                true,
                false,
                &sealed,
                "wateq4f",
                &sealed_input
            ),
            PeAuthority::CoupledRoot
        );
        assert_eq!(
            current_pe_authority(
                PeAuthority::CoupledUnpinned,
                true,
                false,
                &sealed,
                "wateq4f",
                &sealed_input
            ),
            PeAuthority::CoupledUnpinned
        );
        assert!(!PeAuthority::CoupledUnpinned.publishes_pe());
        assert_eq!(
            current_pe_authority(
                PeAuthority::CoupledRoot,
                true,
                true,
                &sealed,
                "wateq4f",
                &sealed_input
            ),
            PeAuthority::Unwitnessed,
            "a failed electron root cannot become authoritative on fallback"
        );
        assert_eq!(
            current_pe_authority(
                PeAuthority::CoupledRoot,
                false,
                false,
                &sealed,
                "wateq4f",
                &sealed_input
            ),
            PeAuthority::Unwitnessed,
            "a cached root from a different current problem is not a witness"
        );
    }

    #[test]
    fn legacy_default_false_is_not_a_witness_but_new_cache_metadata_round_trips() {
        let old = serde_json::json!({
            "key": "old canonical input", "rows": [], "species": [],
            "pe_undetermined": false
        });
        let old: CacheEntry = serde_json::from_value(old).expect("old cache wire shape");
        assert_eq!(old.pe_authority, PeAuthority::Unwitnessed);
        let old_json = serde_json::to_value(&old).unwrap();
        assert!(old_json.get("pe_authority").is_none());

        let mut current = old;
        current.pe_authority = PeAuthority::CoupledRoot;
        let encoded = serde_json::to_value(&current).unwrap();
        assert_eq!(encoded["pe_authority"], "coupled_root");
        let decoded: CacheEntry = serde_json::from_value(encoded).unwrap();
        assert_eq!(decoded.pe_authority, PeAuthority::CoupledRoot);
        assert!(!decoded.pe_undetermined);
    }

    #[test]
    fn checked_postcard_cache_preserves_every_authority_and_thermochemical_entry() {
        let variants = [
            PeAuthority::Unwitnessed,
            PeAuthority::CoupledRoot,
            PeAuthority::CoupledUnpinned,
            PeAuthority::OpenOxygen,
        ];
        let entries = variants
            .into_iter()
            .enumerate()
            .map(|(index, pe_authority)| CacheEntry {
                key: format!("controlled-transport-{index}"),
                rows: vec![vec!["pH".into()], vec!["7".into()]],
                species: vec![],
                saturation: vec![("Halite".into(), index as f64)],
                redox_adjusted: matches!(
                    pe_authority,
                    PeAuthority::CoupledRoot | PeAuthority::CoupledUnpinned
                ),
                pe_undetermined: pe_authority == PeAuthority::CoupledUnpinned,
                pe_authority,
            })
            .collect();
        let cache = CacheData {
            entries,
            neutralisation_kj_per_mol: vec![("wateq4f".into(), -57.3), ("minteq.v4".into(), -55.1)],
        };
        let bytes = postcard::to_allocvec(&cache).expect("new binary layout");
        assert_eq!(&bytes[..CACHE_BINARY_MAGIC.len()], &CACHE_BINARY_MAGIC);
        let replay: CacheData = postcard::from_bytes(&bytes).expect("same source cache transport");
        assert_eq!(replay.entries.len(), 4);
        for (entry, authority) in replay.entries.iter().zip(variants) {
            assert_eq!(entry.pe_authority, authority);
            assert_eq!(
                entry.pe_undetermined,
                authority == PeAuthority::CoupledUnpinned
            );
            assert_eq!(entry.rows[1][0], "7");
        }
        assert_eq!(
            replay.neutralisation_kj_per_mol,
            cache.neutralisation_kj_per_mol
        );
        assert_eq!(replay.entries[3].saturation[0], ("Halite".into(), 3.0));

        let named = serde_json::to_value(&cache).expect("existing named shape");
        assert!(named.get("header").is_none());
        assert!(named["entries"][0].get("pe_authority").is_none());
        assert_eq!(named["entries"][1]["pe_authority"], "coupled_root");
        let from_named: CacheData = serde_json::from_value(named).unwrap();
        assert_eq!(from_named.entries[0].pe_authority, PeAuthority::Unwitnessed);
        assert_eq!(from_named.entries[3].pe_authority, PeAuthority::OpenOxygen);
        let legacy: CacheData = serde_json::from_value(serde_json::json!({
            "entries": [{"key": "old", "rows": [], "species": [], "pe_undetermined": false}]
        }))
        .unwrap();
        assert_eq!(legacy.entries[0].pe_authority, PeAuthority::Unwitnessed);
        assert!(legacy.neutralisation_kj_per_mol.is_empty());
    }

    /// Carbon dioxide that fizzes off takes no electrons of iron or copper with
    /// it; oxygen would, and an unreadable gas is refused.
    #[test]
    fn a_fizz_leaves_the_electron_count_alone() {
        let row = |cells: &[&str]| cells.iter().map(|c| c.to_string()).collect::<Vec<_>>();
        let columns = row(&["Fe(2)", "Fe(3)"]);
        let gas = |name: &str| {
            solid_oxidation_delta(
                &[row(&[name]), row(&["6.0e-5"])],
                &[(name.to_string(), 0.0, 0.0)],
                &columns,
            )
        };
        assert_eq!(gas("CO2(g)"), Some(0.0));
        assert_eq!(gas("O2(g)"), None);
        assert_eq!(gas("nonsense"), None);
    }

    #[test]
    fn a_pe_needs_one_element_in_two_states() {
        let row = |cells: &[&str]| cells.iter().map(|c| c.to_string()).collect::<Vec<_>>();
        let columns = row(&["Fe(2)", "Fe(3)", "Mn(2)"]);
        let couple = |cells: &[&str]| holds_a_couple(&[columns.clone(), row(cells)], &columns);
        assert!(couple(&["1e-4", "2e-6", "0"]));
        assert!(!couple(&["1e-13", "2e-6", "1e-3"]));
    }

    #[test]
    fn checked_postcard_cache_rejects_old_unknown_and_truncated_layouts() {
        #[derive(serde::Serialize)]
        struct OldEntry<'a> {
            key: &'a str,
            rows: &'a [Vec<String>],
            species: &'a [SpeciesDetail],
            saturation: &'a [(String, f64)],
            redox_adjusted: bool,
            pe_undetermined: bool,
        }
        #[derive(serde::Serialize)]
        struct OldData<'a> {
            entries: Vec<OldEntry<'a>>,
            neutralisation_kj_per_mol: Vec<(&'a str, f64)>,
        }
        let rows = vec![vec!["pH".into()], vec!["7".into()]];
        let old = OldData {
            entries: vec![
                OldEntry {
                    key: "old-a",
                    rows: &rows,
                    species: &[],
                    saturation: &[],
                    redox_adjusted: false,
                    pe_undetermined: false,
                },
                OldEntry {
                    key: "old-b",
                    rows: &rows,
                    species: &[],
                    saturation: &[],
                    redox_adjusted: false,
                    pe_undetermined: false,
                },
            ],
            neutralisation_kj_per_mol: vec![("wateq4f", -57.3)],
        };
        let old_bytes = postcard::to_allocvec(&old).unwrap();
        assert!(postcard::from_bytes::<CacheData>(&old_bytes).is_err());

        let new_bytes = postcard::to_allocvec(&CacheData {
            entries: vec![],
            neutralisation_kj_per_mol: vec![("wateq4f".into(), -57.3)],
        })
        .unwrap();
        for cutoff in [0, CACHE_BINARY_MAGIC.len(), new_bytes.len() - 1] {
            assert!(postcard::from_bytes::<CacheData>(&new_bytes[..cutoff]).is_err());
        }
        let mut unknown = new_bytes.clone();
        unknown[CACHE_BINARY_MAGIC.len()] = CACHE_BINARY_VERSION + 1;
        assert!(postcard::from_bytes::<CacheData>(&unknown).is_err());
        let mut other_format = new_bytes;
        other_format[0] ^= 1;
        assert!(postcard::from_bytes::<CacheData>(&other_format).is_err());
    }
}

#[cfg(test)]
mod clock_co2_boundary_tests {
    use super::*;
    use kerotakis_core::VesselId;

    #[test]
    fn clock_pose_keeps_parked_parcel_and_refuses_overdraw_or_ambiguous_carbon() {
        let mut vessel = Vessel::new(VesselId(4), "clock input");
        vessel.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        vessel.pending_co2_transfer_mol =
            0.5 * kerotakis_core::clock::co2_spending_floor_mol(&vessel);
        let parked = partition(&vessel);
        assert_eq!(parked.as_ref().unwrap().clock_co2_applied_mol, 0.0);
        assert!(validate_clock_boundary(&vessel, parked.as_ref()).is_ok());

        vessel.pending_co2_transfer_mol = 2e-6;
        let posed = partition(&vessel);
        assert_eq!(posed.as_ref().unwrap().clock_co2_applied_mol, 2e-6);
        assert!(validate_clock_boundary(&vessel, posed.as_ref()).is_ok());
        let mut ambiguous = posed.unwrap();
        ambiguous.totals.push(("C(4)".into(), 1e-7));
        assert!(validate_clock_boundary(&vessel, Some(&ambiguous)).is_err());

        vessel.pending_co2_transfer_mol = -2e-6;
        assert!(validate_clock_boundary(&vessel, partition(&vessel).as_ref()).is_err());
        vessel.pending_co2_transfer_mol = f64::NAN;
        assert!(validate_clock_boundary(&vessel, partition(&vessel).as_ref()).is_err());
    }
}

#[cfg(test)]
mod canonical_physical_closure_tests {
    use super::*;
    use kerotakis_core::{material::MaterialBasis, vessel::UnresolvedMaterialPortion, VesselId};

    fn state() -> Vessel {
        let mut vessel = Vessel::new(VesselId(0), "canonical control");
        vessel.deposit(SpeciesId::new("water"), Moles(5.55), Phase::Liquid);
        vessel.deposit(SpeciesId::new("HCO3-"), Moles(0.01), Phase::Aqueous);
        vessel.free_proton = 1e-10;
        vessel.free_hydroxide = 1e-7;
        vessel.solute_charge = -0.01;
        vessel.co2_partial_pressure_atm = Some(0.0004);
        vessel.solution = Some(SolutionInfo {
            scope: SolutionScope::Complete,
            solvent_kg: Some(0.09998),
            particle_molality: Some(0.1),
            pe: None,
            redox: Vec::new(),
            ph: 8.3,
            ionic_strength: 0.1,
            species: vec![SpeciesDetail {
                name: "H2O".into(),
                molality: 55.51,
                activity: 0.999,
            }],
            provenance: Some(Provenance::new(
                "PHREEQC",
                "wateq4f.dat",
                "Davies",
                Vec::new(),
                Phrase::bare("test.canonical", "canonical test route"),
            )),
            solvent_activity: None,
        });
        vessel
    }

    fn quote(joules: f64) -> AqueousPass {
        AqueousPass {
            events: Vec::new(),
            heat_quote_j: joules,
            heat_mode: HeatMode::Priced,
            component_certificate: ComponentCertificate::Represented,
            db_tag: "wateq4f",
            reservoirs: vec!["CO2".into()],
            clock_co2_applied_mol: 0.0,
            h2s_parcel_applied_mol: 0.0,
            nh3_parcel_applied_mol: 0.0,
            secondary_disposition: SecondaryDisposition::Declined(SecondaryDecline::Unsupported),
            pending_secondary: None,
        }
    }

    #[test]
    fn concentrated_noise_buys_work_but_never_physical_acceptance() {
        for settles in [true, false] {
            let mut vessel = state();
            let original = serde_json::to_vec(&vessel).unwrap();
            let mut calls: usize = 0;
            let answer = PhreeqcEquilibrator::solve_at_temperature_with(
                &mut vessel,
                |candidate, _, _, _| {
                    calls += 1;
                    let info = candidate.solution.as_mut().unwrap();
                    info.ionic_strength = 2.0;
                    info.ph = if calls.is_multiple_of(2)
                        || (settles && calls > MAX_CANONICAL_AQUEOUS_PASSES)
                    {
                        8.3
                    } else {
                        8.30002
                    };
                    Ok(quote(0.0))
                },
            );
            if settles {
                answer.unwrap();
                assert_eq!(calls, MAX_CANONICAL_AQUEOUS_PASSES + 1);
            } else {
                assert!(matches!(answer, Err(SolveError::NotConverged { .. })));
                assert_eq!(calls, MAX_EXTENDED_AQUEOUS_PASSES);
                assert_eq!(serde_json::to_vec(&vessel).unwrap(), original);
            }
        }
    }

    fn pending_state() -> Vessel {
        let mut vessel = state();
        vessel.unresolved_materials.push(UnresolvedMaterialPortion {
            material: "whole_milk".into(),
            recipe_id: "household/whole-milk-surrogate".into(),
            recipe_version: 1,
            basis: MaterialBasis::MassFraction,
            amount: 12.0,
            enzyme_hydrolysis: None,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
        });
        vessel.step_start = Some(kerotakis_core::vessel::StepStart::capture(&vessel));
        vessel
    }

    /// Controlled protocol answer, not a native chemistry prediction. Even its
    /// queued question uses the actual preparer's capability/input/key logic.
    fn pending_pass(vessel: &Vessel, heat: f64) -> AqueousPass {
        let problem = partition(vessel).unwrap();
        let value = |column: &str| {
            if column == "mass_H2O" {
                Some(0.09998)
            } else {
                problem
                    .elements
                    .iter()
                    .any(|name| name == column)
                    .then_some(0.1)
            }
        };
        let PreparedSecondary::Question(question) = PhreeqcEquilibrator::prepare_secondary(
            vessel,
            &problem,
            "wateq4f",
            &value,
            SecondaryFirstHint::Auto,
            None,
        ) else {
            panic!("controlled supported carbon question must be prepared");
        };
        let mut pass = quote(heat);
        pass.component_certificate = ComponentCertificate::ReservoirWithOpaque;
        pass.secondary_disposition = SecondaryDisposition::Pending;
        pass.pending_secondary = Some(question);
        let witness = AuxiliaryPoseWitness::capture(vessel, &pass);
        pass.pending_secondary.as_mut().unwrap().witness = Some(witness);
        pass
    }

    fn controlled_secondary(activity: f64) -> SecondaryResult {
        let mut provenance = secondary_provenance();
        provenance.water_activity = activity;
        SecondaryResult {
            provenance: Some(provenance),
            disposition: SecondaryDisposition::Accepted,
        }
    }

    #[test]
    fn primary_progress_never_clears_pending_or_grants_full_acceptance() {
        let vessel = pending_state();
        let before = pending_pass(&vessel, 0.0);
        let after = pending_pass(&vessel, 0.0);
        assert_eq!(
            canonical_primary_progress(&vessel, &vessel, &before, &after).unwrap(),
            PrimaryProgress::ReadyForAuxiliary
        );
        assert!(before.has_pending_secondary().unwrap() && after.has_pending_secondary().unwrap());
        assert!(canonical_physical_delta_closed(&vessel, &vessel, &before, &after, 0.0).is_err());

        let mut caller = vessel.clone();
        let original = serde_json::to_vec(&caller).unwrap();
        let error = PhreeqcEquilibrator::solve_at_temperature_using(
            &mut caller,
            AuxiliaryPolicy::DeferReservoir,
            |work| match work {
                AqueousWork::Pose { candidate, .. } => {
                    let mut pass = pending_pass(candidate, 0.0);
                    pass.component_certificate = ComponentCertificate::Represented;
                    Ok(pass)
                }
                AqueousWork::Fulfil { .. } => panic!("wrong owner must fail before fulfilment"),
            },
        )
        .expect_err("a represented owner cannot retain a queued reservoir answer");
        assert!(matches!(error, SolveError::NotConverged { .. }));
        assert_eq!(serde_json::to_vec(&caller).unwrap(), original);
    }

    #[test]
    fn queued_auxiliary_refuses_wrong_temperature_before_native_dispatch() {
        let vessel = pending_state();
        let pass = pending_pass(&vessel, 0.0);
        let question = pass.pending_secondary.as_ref().unwrap();
        question.validate_pose(&vessel, &pass).unwrap();
        let mut different = vessel.clone();
        different.temperature.0 += 0.01;
        assert!(question.validate_pose(&different, &pass).is_err());
    }

    #[test]
    fn queued_auxiliary_refuses_wrong_stock_and_whole_step_heat_origin() {
        let vessel = pending_state();
        let mut pass = pending_pass(&vessel, 0.0);
        let mut different = vessel.clone();
        different.contents[0].moles.0 += 1e-8;
        assert!(pass
            .pending_secondary
            .as_ref()
            .unwrap()
            .validate_pose(&different, &pass)
            .is_err());
        let mut different_origin = vessel.clone();
        different_origin
            .step_start
            .as_mut()
            .unwrap()
            .gas_out
            .push((SpeciesId::new("CO2"), Moles(1e-8)));
        assert!(pass
            .pending_secondary
            .as_ref()
            .unwrap()
            .validate_pose(&different_origin, &pass)
            .is_err());
        let mut different_heat_owner = vessel.clone();
        different_heat_owner.aqueous_heat =
            kerotakis_core::vessel::AqueousHeatOwnership::UnmodeledContinuation;
        assert!(pass
            .pending_secondary
            .as_ref()
            .unwrap()
            .validate_pose(&different_heat_owner, &pass)
            .is_err());
        pass.heat_quote_j = 1.0;
        assert!(pass
            .pending_secondary
            .as_ref()
            .unwrap()
            .validate_pose(&vessel, &pass)
            .is_err());
    }

    #[test]
    fn queued_auxiliary_refuses_database_fingerprint_input_or_key_drift() {
        let vessel = pending_state();
        for field in ["fingerprint", "input", "key"] {
            let mut pass = pending_pass(&vessel, 0.0);
            let question = pass.pending_secondary.as_mut().unwrap();
            match field {
                "fingerprint" => question.database_fingerprint.push('0'),
                "input" => question.input.push_str("# different question\n"),
                "key" => question.key.push('0'),
                _ => unreachable!(),
            }
            assert!(question.validate_input().is_err());
        }
    }

    #[test]
    fn both_adjacent_queued_answers_are_completed_before_full_acceptance_and_routing() {
        let mut vessel = pending_state();
        let mut operations = Vec::new();
        let (events, _, closed, _) = PhreeqcEquilibrator::solve_at_temperature_using(
            &mut vessel,
            AuxiliaryPolicy::DeferReservoir,
            |work| match work {
                AqueousWork::Pose {
                    candidate,
                    auxiliary_policy,
                    ..
                } => {
                    assert_eq!(auxiliary_policy, AuxiliaryPolicy::DeferReservoir);
                    operations.push("pose");
                    Ok(pending_pass(candidate, 0.0))
                }
                AqueousWork::Fulfil { candidate, pass } => {
                    operations.push("fulfil");
                    PhreeqcEquilibrator::complete_secondary_result(
                        candidate,
                        pass,
                        controlled_secondary(0.9989),
                    )
                }
            },
        )
        .unwrap();
        assert!(closed);
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, Event::SolutionRouted { .. }))
                .count(),
            1
        );
        assert_eq!(operations, ["pose", "pose", "fulfil", "fulfil"]);
        let info = vessel.solution.as_ref().unwrap();
        assert_eq!(
            info.solvent_activity.as_ref().unwrap().water_activity,
            0.9989
        );
        let provenance = info.provenance.as_ref().unwrap();
        assert!(provenance.routing.contains("second speciation"));
        assert_eq!(provenance.routing, provenance.routing_in(Locale::EN));
        assert_eq!(vessel.aqueous_routing_said, Some(provenance.source_key()));
    }

    #[test]
    fn actual_paired_auxiliary_delta_failure_replays_eagerly_and_keeps_global_cap_rollback() {
        for coordinate in ["water_activity", "particle_molality", "ionic_strength"] {
            let mut vessel = pending_state();
            let original = serde_json::to_vec(&vessel).unwrap();
            let mut poses: usize = 0;
            let mut fulfilments: usize = 0;
            let mut eager_poses: usize = 0;
            let failure = PhreeqcEquilibrator::solve_at_temperature_using(
                &mut vessel,
                AuxiliaryPolicy::DeferReservoir,
                |work| match work {
                    AqueousWork::Pose {
                        candidate,
                        auxiliary_policy,
                        ..
                    } => {
                        poses += 1;
                        if auxiliary_policy == AuxiliaryPolicy::DeferReservoir {
                            candidate.solution.as_mut().unwrap().solvent_activity = None;
                            Ok(pending_pass(candidate, 0.0))
                        } else {
                            eager_poses += 1;
                            candidate.free_proton =
                                if poses.is_multiple_of(2) { 0.0 } else { 1e-9 };
                            let mut pass = quote(0.0);
                            pass.component_certificate = ComponentCertificate::ReservoirWithOpaque;
                            Ok(pass)
                        }
                    }
                    AqueousWork::Fulfil { candidate, pass } => {
                        fulfilments += 1;
                        let mut result = controlled_secondary(0.9989);
                        if fulfilments == 2 {
                            let auxiliary = result.provenance.as_mut().unwrap();
                            match coordinate {
                                "water_activity" => auxiliary.water_activity += 2e-9,
                                "particle_molality" => auxiliary.particle_molality += 2e-9,
                                "ionic_strength" => auxiliary.ionic_strength += 2e-9,
                                _ => unreachable!(),
                            }
                        }
                        PhreeqcEquilibrator::complete_secondary_result(candidate, pass, result)
                    }
                },
            )
            .expect_err("primary stability cannot excuse an actual auxiliary mismatch");
            assert!(matches!(failure, SolveError::NotConverged { .. }));
            assert_eq!(poses, MAX_CANONICAL_AQUEOUS_PASSES);
            assert_eq!(fulfilments, 2);
            assert!(eager_poses > 0);
            assert_eq!(serde_json::to_vec(&vessel).unwrap(), original);
        }
    }

    #[test]
    fn pending_floor_transition_replays_eagerly_from_original_owner() {
        let mut vessel = pending_state();
        let original = vessel.clone();
        let mut poses: usize = 0;
        let (_, _, closed, _) = PhreeqcEquilibrator::solve_at_temperature_using(
            &mut vessel,
            AuxiliaryPolicy::DeferReservoir,
            |work| match work {
                AqueousWork::Pose {
                    candidate,
                    past,
                    owner,
                    hint,
                    auxiliary_policy,
                } => {
                    poses += 1;
                    if poses == 1 {
                        return Ok(pending_pass(candidate, 0.0));
                    }
                    if poses == 2 {
                        let mut pass = quote(0.0);
                        pass.component_certificate = ComponentCertificate::ReservoirWithOpaque;
                        pass.secondary_disposition = SecondaryDisposition::BelowInputFloor;
                        return Ok(pass);
                    }
                    assert_eq!(auxiliary_policy, AuxiliaryPolicy::Eager);
                    if poses == 3 {
                        assert_eq!(owner, ComponentCertificate::Uncertified);
                        assert_eq!(hint, FirstPoseHint::default());
                        assert!(past.is_empty());
                        assert_eq!(candidate.contents, original.contents);
                        assert_eq!(candidate.step_start, original.step_start);
                    }
                    let mut pass = quote(0.0);
                    pass.component_certificate = ComponentCertificate::ReservoirWithOpaque;
                    Ok(pass)
                }
                AqueousWork::Fulfil { .. } => panic!("a floor decision is not an invented answer"),
            },
        )
        .unwrap();
        assert!(closed);
        assert_eq!(poses, 4);
        assert_eq!(vessel.step_start, original.step_start);
    }

    #[test]
    fn old_controlled_adapter_cannot_invent_queued_auxiliary_answers() {
        let mut vessel = pending_state();
        let original = serde_json::to_vec(&vessel).unwrap();
        let seed = PhreeqcEquilibrator::first_pose_at_temperature_with(&vessel, |candidate| {
            Ok(pending_pass(candidate, 0.0))
        })
        .unwrap();
        let failure =
            PhreeqcEquilibrator::resume_first_pose_with(&mut vessel, seed, |candidate, _, _, _| {
                Ok(pending_pass(candidate, 0.0))
            })
            .expect_err("the old pose-only adapter has no authority to fulfil a native question");
        assert!(matches!(failure, SolveError::NotConverged { .. }));
        assert_eq!(serde_json::to_vec(&vessel).unwrap(), original);
    }

    #[test]
    fn auxiliary_decline_remains_typed_and_missing_result_cannot_be_accepted() {
        let mut vessel = pending_state();
        let pass = pending_pass(&vessel, 0.0);
        let resolved = PhreeqcEquilibrator::complete_secondary_result(
            &mut vessel,
            pass,
            SecondaryResult::declined(SecondaryDisposition::Declined(
                SecondaryDecline::EngineFailure,
            )),
        )
        .unwrap();
        assert_eq!(
            resolved.secondary_disposition,
            SecondaryDisposition::Declined(SecondaryDecline::EngineFailure)
        );
        assert!(!resolved.has_pending_secondary().unwrap());
        assert!(vessel.solution.as_ref().unwrap().solvent_activity.is_none());
        let pass = pending_pass(&vessel, 0.0);
        let original = serde_json::to_vec(&vessel).unwrap();
        assert!(PhreeqcEquilibrator::complete_secondary_result(
            &mut vessel,
            pass,
            SecondaryResult {
                provenance: None,
                disposition: SecondaryDisposition::Accepted
            },
        )
        .is_err());
        assert_eq!(serde_json::to_vec(&vessel).unwrap(), original);
    }

    #[test]
    fn resumed_first_pose_counts_toward_the_same_eight_pass_cap_and_rolls_back() {
        let mut vessel = state();
        vessel.step_start = Some(kerotakis_core::vessel::StepStart::capture(&vessel));
        let original = serde_json::to_vec(&vessel).unwrap();
        let mut calls: usize = 0;
        let mut solve = |candidate: &mut Vessel,
                         _past: &[Event],
                         _owner: ComponentCertificate,
                         _hint: FirstPoseHint| {
            calls += 1;
            candidate.free_proton = if calls.is_multiple_of(2) { 0.0 } else { 1e-9 };
            Ok(quote(0.0))
        };
        let seed = PhreeqcEquilibrator::first_pose_at_temperature_with(&vessel, |candidate| {
            solve(
                candidate,
                &[],
                ComponentCertificate::Uncertified,
                FirstPoseHint::default(),
            )
        })
        .unwrap();
        let error = PhreeqcEquilibrator::resume_first_pose_with(&mut vessel, seed, solve)
            .expect_err("the seed must not buy a ninth physical pose");
        assert!(matches!(error, SolveError::NotConverged { .. }));
        assert_eq!(calls, MAX_CANONICAL_AQUEOUS_PASSES);
        assert_eq!(serde_json::to_vec(&vessel).unwrap(), original);
    }

    #[test]
    fn resumed_first_pose_never_repeats_native_first_input_or_recaptures_heat_origin() {
        let mut vessel = state();
        vessel.step_start = Some(kerotakis_core::vessel::StepStart::capture(&vessel));
        let origin = vessel.step_start.clone();
        let mut calls = 0;
        let mut solve = |candidate: &mut Vessel,
                         past: &[Event],
                         owner: ComponentCertificate,
                         hint: FirstPoseHint| {
            calls += 1;
            assert!(past.is_empty());
            assert_eq!(hint, FirstPoseHint::default());
            assert_eq!(candidate.step_start, origin);
            assert_eq!(
                owner,
                if calls == 1 {
                    ComponentCertificate::Uncertified
                } else {
                    ComponentCertificate::Represented
                }
            );
            Ok(quote(0.0))
        };
        let seed = PhreeqcEquilibrator::first_pose_at_temperature_with(&vessel, |candidate| {
            solve(
                candidate,
                &[],
                ComponentCertificate::Uncertified,
                FirstPoseHint::default(),
            )
        })
        .unwrap();
        let (_, heat, closed, clock) =
            PhreeqcEquilibrator::resume_first_pose_with(&mut vessel, seed, solve).unwrap();
        assert_eq!(calls, 2);
        assert!(closed);
        assert_eq!(heat, 0.0);
        assert_eq!(clock, 0.0);
        assert_eq!(vessel.step_start, origin);
    }

    #[test]
    fn mismatched_first_pose_temperature_is_refused_without_committing() {
        let mut vessel = state();
        let original = serde_json::to_vec(&vessel).unwrap();
        let mut seed =
            PhreeqcEquilibrator::first_pose_at_temperature_with(&vessel, |_| Ok(quote(0.0)))
                .unwrap();
        seed.trial.temperature.0 += 0.01;
        let error = PhreeqcEquilibrator::resume_first_pose_with(&mut vessel, seed, |_, _, _, _| {
            panic!("a mismatched seed must not issue a reentry")
        })
        .expect_err("a seed belongs to exactly its original temperature");
        assert!(matches!(error, SolveError::NotConverged { .. }));
        assert_eq!(serde_json::to_vec(&vessel).unwrap(), original);
    }

    #[test]
    fn provisional_two_cycle_cannot_witness_final_strict_thermal_convergence() {
        let start = state();
        let guess = start.temperature.0;
        let next = guess + 2e-5;
        assert!(aqueous_thermal_pose_converged(
            &start,
            guess,
            next,
            None,
            None,
            Some(next),
        ));
        assert!(!aqueous_thermal_pose_converged(
            &start, guess, next, None, None, None,
        ));
    }

    #[test]
    fn final_strict_heat_and_volume_both_have_to_satisfy_the_thermal_map() {
        let mut start = state();
        start.headspace = Headspace::PressureControlled {
            pressure: kerotakis_core::Pascal(101325.0),
            volume: kerotakis_core::Liters(0.1),
        };
        let guess = start.temperature.0;
        let volume = start.headspace_volume();
        let provisional_next = aqueous_temperature_target(&start, &start, 0.0, true);
        assert!(aqueous_thermal_pose_converged(
            &start,
            guess,
            provisional_next,
            volume,
            volume,
            None,
        ));
        let strict_next = aqueous_temperature_target(&start, &start, 1.0, true);
        assert!(!aqueous_thermal_pose_converged(
            &start,
            guess,
            strict_next,
            volume,
            volume,
            None,
        ));
        assert!(!aqueous_thermal_pose_converged(
            &start,
            guess,
            provisional_next,
            volume,
            Some(kerotakis_core::Liters(0.11)),
            None,
        ));
    }

    #[test]
    fn reservoir_certificate_requires_current_native_numerical_coordinates() {
        // Pure admission predicate, not a synthetic chemistry result.
        let mut vessel = state();
        assert!(complete_reservoir_diagnostics(&vessel));
        vessel.solution.as_mut().unwrap().particle_molality = None;
        assert!(!complete_reservoir_diagnostics(&vessel));
        vessel.solution.as_mut().unwrap().particle_molality = Some(0.1);
        vessel.solution.as_mut().unwrap().scope = SolutionScope::SolventOnly;
        assert!(!complete_reservoir_diagnostics(&vessel));
        vessel.solution.as_mut().unwrap().scope = SolutionScope::Complete;
        vessel.solution.as_mut().unwrap().species.clear();
        assert!(!complete_reservoir_diagnostics(&vessel));
    }

    #[test]
    fn reservoir_opaque_owner_spends_global_eight_pass_cap_and_rolls_back() {
        // Controlled answer sequence exercises the same production bounded
        // driver that native reservoir answers enter. It is not a chemistry
        // forecast: alternating diagnostics are intentionally nonphysical.
        let mut vessel = state();
        vessel.unresolved_materials.push(UnresolvedMaterialPortion {
            material: "red_cabbage_juice".into(),
            recipe_id: "household/red-cabbage-juice-surrogate".into(),
            recipe_version: 1,
            basis: MaterialBasis::MassFraction,
            amount: 0.197,
            enzyme_hydrolysis: None,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
        });
        let original = serde_json::to_vec(&vessel).unwrap();
        let mut calls: usize = 0;
        let failure = PhreeqcEquilibrator::solve_at_temperature_with(
            &mut vessel,
            |candidate, _, owner, _| {
                calls += 1;
                assert_eq!(
                    owner,
                    if calls == 1 {
                        ComponentCertificate::Uncertified
                    } else {
                        ComponentCertificate::ReservoirWithOpaque
                    }
                );
                candidate.free_proton = if calls.is_multiple_of(2) { 0.0 } else { 1e-9 };
                let mut pass = quote(0.0);
                pass.component_certificate = ComponentCertificate::ReservoirWithOpaque;
                Ok(pass)
            },
        )
        .expect_err("alternating physical diagnostics cannot close a reservoir answer");
        assert!(matches!(failure, SolveError::NotConverged { .. }));
        assert_eq!(calls, MAX_CANONICAL_AQUEOUS_PASSES);
        assert_eq!(serde_json::to_vec(&vessel).unwrap(), original);
    }

    #[cfg(feature = "engine")]
    /// Every supplied hydrate, posed on every routed database, is either
    /// posed as a phase that database can name or dissolved into the
    /// element totals with its crystal water credited to the solvent —
    /// never skipped. The skip is what lost bischofite's magnesium: a
    /// pitzer-only phase on the wateq4f route was kept, `build_input` could
    /// not name it, and the solid became nothing.
    #[test]
    fn a_hydrate_the_route_cannot_pose_is_dissolved_not_dropped() {
        let solver = PhreeqcEquilibrator::new().expect("native dataset constructor");
        let water_mol = 5.534_276_991_396_059;
        let n = 0.004;
        let mut checked = 0;
        let mut freed = 0;
        for data in species::REGISTRY {
            let Some(DerivedRole::Mineral { phase, elements }) = derived::role(data.key) else {
                continue;
            };
            let Some(dp) = derived::phase_by_name(phase) else {
                continue;
            };
            if dp.waters <= 0.0 {
                continue;
            }
            for db in derived::DB_TAGS.iter().copied() {
                let mut vessel = Vessel::new(VesselId(0), "hydrate route");
                vessel.deposit(SpeciesId::new("water"), Moles(water_mol), Phase::Liquid);
                vessel.deposit(SpeciesId::new(data.key), Moles(n), Phase::Solid);
                let Ok(Some(setup)) = solver.setup_problem(&vessel, Some(db)) else {
                    continue;
                };
                checked += 1;
                let problem = &setup.problem;
                for (name, moles, _) in &problem.phases {
                    assert!(
                        *moles <= 0.0 || posed_phase(name, setup.db_tag).is_some(),
                        "{} on {db}: {name} would be skipped by build_input",
                        data.key
                    );
                }
                let posed: f64 = problem
                    .phases
                    .iter()
                    .filter(|(name, ..)| {
                        derived::phase_by_name(name).is_some_and(|p| p.species == data.key)
                    })
                    .map(|(_, moles, _)| *moles)
                    .sum();
                let dissolved = setup
                    .freed_phases
                    .iter()
                    .filter(|(name, _)| {
                        derived::phase_by_name(name).is_some_and(|p| p.species == data.key)
                    })
                    .map(|(_, moles)| *moles)
                    .sum::<f64>();
                // One with a measured solubility goes in whole: what comes
                // out again is the curve's business, not the database's.
                let measured = kerotakis_core::solubility::row_for(data.key).is_some();
                let dissolved = if measured { n } else { dissolved };
                assert!(
                    (posed + dissolved - n).abs() < 1e-15,
                    "{} on {db}: posed {posed} + dissolved {dissolved} != {n}",
                    data.key
                );
                for (element, coefficient) in elements {
                    let total: f64 = problem
                        .totals
                        .iter()
                        .filter(|(e, _)| e == element)
                        .map(|(_, m)| *m)
                        .sum();
                    assert!(
                        (total - coefficient * dissolved).abs() < 1e-15,
                        "{} on {db}: {element} total {total} vs {}",
                        data.key,
                        coefficient * dissolved
                    );
                }
                let kgw = (water_mol + dp.waters * dissolved) * WATER_MOLAR_MASS / 1000.0;
                assert!(
                    (problem.kgw - kgw).abs() < 1e-15,
                    "{} on {db}: crystal water {} kg vs {kgw}",
                    data.key,
                    problem.kgw
                );
                if dissolved > 0.0 {
                    freed += 1;
                }
            }
        }
        assert!(checked >= 6, "too few hydrate routes examined: {checked}");
        // Today every registry hydrate is defined on each route it can
        // reach, so `freed` may be zero; the freeing path itself is pinned
        // end to end by a pitzer-only hydrate (bischofite) where one ships.
        let _ = freed;
        assert_eq!(solver.engine_calls(), 0, "setup only");
    }

    /// A strong solution is solved on `pitzer.dat`. A solid that file could
    /// not pose would be dissolved whole there: 20 g of barium carbonate in
    /// a beaker of water used to vanish.
    #[test]
    fn the_strong_route_can_pose_every_solid_of_its_elements() {
        let pitzer = derived::index_for("pitzer");
        let missing: Vec<&str> = species::REGISTRY
            .iter()
            .filter(|data| kerotakis_core::solubility::row_for(data.key).is_none())
            .filter_map(|data| match derived::role(data.key)? {
                DerivedRole::Mineral { phase, elements }
                    if elements.iter().all(|(el, _)| pitzer.has_element(el))
                        && posed_phase(phase, "pitzer").is_none() =>
                {
                    Some(data.key)
                }
                _ => None,
            })
            .collect();
        assert_eq!(missing, Vec::<&str>::new());
    }

    #[test]
    fn original_bicarbonate_boundary_keeps_the_one_molal_route_selection() {
        let solver = PhreeqcEquilibrator::new().expect("native dataset constructor");
        let make_input = |bicarbonate_mol: f64| {
            let mut vessel = Vessel::new(VesselId(0), "original bicarbonate route boundary");
            vessel.deposit(
                SpeciesId::new("water"),
                Moles(5.534_276_991_396_059),
                Phase::Liquid,
            );
            vessel.deposit(
                SpeciesId::new("NaHCO3"),
                Moles(bicarbonate_mol),
                Phase::Solid,
            );
            vessel
        };
        let dilute = make_input(0.049);
        let concentrated = make_input(0.05);
        let dilute_problem = partition(&dilute).expect("represented dilute bicarbonate");
        let concentrated_problem =
            partition(&concentrated).expect("represented boundary bicarbonate");
        assert!((concentrated_problem.kgw - 0.0997).abs() < 1e-12);
        let dilute_potential = potential_molality(&dilute_problem, dilute.temperature.0);
        let concentrated_potential =
            potential_molality(&concentrated_problem, concentrated.temperature.0);
        assert!(
            dilute_potential < 1.0,
            "unchanged potential-load rule: {dilute_potential}"
        );
        assert!(
            concentrated_potential > 1.0,
            "unchanged potential-load rule: {concentrated_potential}"
        );
        let dilute_setup = solver.setup_problem(&dilute, None).unwrap().unwrap();
        let concentrated_setup = solver.setup_problem(&concentrated, None).unwrap().unwrap();
        assert_eq!(dilute_setup.db_tag, "wateq4f");
        assert_eq!(concentrated_setup.db_tag, "pitzer");
        assert!(concentrated_setup
            .problem
            .phases
            .iter()
            .any(|(phase, moles, _)| phase == "Nahcolite" && *moles > 0.0));
        assert_eq!(
            solver.engine_calls(),
            0,
            "test must inspect setup, not solve the state"
        );
    }

    #[test]
    fn changed_explanation_keeps_physical_authority_and_publishes_only_final_route() {
        let mut before = state();
        let first_provenance = before
            .solution
            .as_ref()
            .unwrap()
            .provenance
            .as_ref()
            .unwrap()
            .clone();
        before.aqueous_routing_said = Some(first_provenance.source_key());
        let mut after = before.clone();
        after
            .solution
            .as_mut()
            .unwrap()
            .provenance
            .as_mut()
            .unwrap()
            .say_routing(Phrase::bare(
                "test.canonical-final",
                "accepted final explanation",
            ));
        let final_provenance = after
            .solution
            .as_ref()
            .unwrap()
            .provenance
            .as_ref()
            .unwrap()
            .clone();
        after.aqueous_routing_said = Some(final_provenance.source_key());
        assert_ne!(first_provenance.source_key(), final_provenance.source_key());
        assert!(
            canonical_physical_delta_closed(&before, &after, &quote(0.0), &quote(0.0), 0.0)
                .unwrap()
        );

        let provisional = Event::SolutionRouted {
            vessel: before.id,
            provenance: first_provenance,
        };
        let events =
            closed_aqueous_events(&before, &after, &[provisional], &BTreeMap::new()).unwrap();
        let routed = events
            .iter()
            .filter_map(|event| match event {
                Event::SolutionRouted { provenance, .. } => Some(provenance),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(routed, vec![&final_provenance]);

        let same_final = closed_aqueous_events(&after, &after, &[], &BTreeMap::new()).unwrap();
        assert!(!same_final
            .iter()
            .any(|event| matches!(event, Event::SolutionRouted { .. })));
    }

    #[test]
    fn actual_model_or_typed_electron_authority_cannot_change_under_narrative_cover() {
        let before = state();
        let mut changed = before.clone();
        changed
            .solution
            .as_mut()
            .unwrap()
            .provenance
            .as_mut()
            .unwrap()
            .model = "another model".into();
        assert!(
            canonical_physical_delta_closed(&before, &changed, &quote(0.0), &quote(0.0), 0.0)
                .is_err()
        );

        let mut changed = before.clone();
        changed.solution.as_mut().unwrap().pe = Some(3.0);
        assert!(
            canonical_physical_delta_closed(&before, &changed, &quote(0.0), &quote(0.0), 0.0)
                .is_err()
        );

        let mut before_redox = before.clone();
        before_redox
            .solution
            .as_mut()
            .unwrap()
            .redox
            .push(kerotakis_core::RedoxState {
                element: "Fe".into(),
                oxidation: 2,
                molality: 0.001,
            });
        let mut after_redox = before_redox.clone();
        after_redox.solution.as_mut().unwrap().redox[0].molality += 2e-10;
        assert!(!canonical_physical_delta_closed(
            &before_redox,
            &after_redox,
            &quote(0.0),
            &quote(0.0),
            0.0
        )
        .unwrap());
    }

    #[test]
    fn only_exhausted_native_inorganic_carbon_can_remove_the_co2_owner() {
        let previous = BTreeSet::from(["CO2".to_string(), "O2".to_string()]);
        let without_co2 = BTreeSet::from(["O2".to_string()]);
        let without_o2 = BTreeSet::from(["CO2".to_string()]);
        let mut vessel = state();
        assert!(!reviewed_co2_exhaustion(&previous, &without_co2, &vessel));
        vessel
            .contents
            .retain(|portion| portion.species.0 != "HCO3-");
        vessel.deposit(SpeciesId::new("CH3COOH"), Moles(0.005), Phase::Liquid);
        let acetate_problem = partition(&vessel).unwrap();
        assert!(acetate_problem
            .totals
            .iter()
            .any(|(key, _)| key == "Acetate"));
        assert!(!acetate_problem
            .totals
            .iter()
            .any(|(key, _)| key == "C" || key.starts_with("C(")));
        assert!(reviewed_co2_exhaustion(&previous, &without_co2, &vessel));
        assert!(!reviewed_co2_exhaustion(&previous, &without_o2, &vessel));
        vessel.deposit(SpeciesId::new("HCO3-"), Moles(2.0 * TRACE), Phase::Aqueous);
        assert!(!reviewed_co2_exhaustion(&previous, &without_co2, &vessel));
        vessel
            .contents
            .retain(|portion| portion.species.0 != "HCO3-");
        vessel.deposit(SpeciesId::new("CaCO3"), Moles(2.0 * TRACE), Phase::Solid);
        assert!(!reviewed_co2_exhaustion(&previous, &without_co2, &vessel));
        vessel
            .contents
            .retain(|portion| portion.species.0 != "CaCO3");
        vessel.deposit(SpeciesId::new("CO2"), Moles(2.0 * TRACE), Phase::Gas);
        assert!(!reviewed_co2_exhaustion(&previous, &without_co2, &vessel));
        vessel
            .contents
            .retain(|portion| !(portion.species.0 == "CO2" && portion.phase == Phase::Gas));
        vessel.deposit(SpeciesId::new("CO2"), Moles(2.0 * TRACE), Phase::Solid);
        assert!(!reviewed_co2_exhaustion(&previous, &without_co2, &vessel));
    }

    #[test]
    fn individual_stock_and_global_heat_both_have_to_close() {
        let before = state();
        let mut small = before.clone();
        small.contents[0].moles.0 += 5e-11;
        small.solute_charge += 5e-11;
        small.solution.as_mut().unwrap().ph += 5e-7;
        assert!(
            canonical_physical_delta_closed(&before, &small, &quote(1.0), &quote(1.0005), 0.0)
                .unwrap()
        );
        let mut moving = small.clone();
        moving.contents[1].moles.0 += 2e-10;
        assert!(!canonical_physical_delta_closed(
            &before,
            &moving,
            &quote(1.0),
            &quote(1.0005),
            0.0
        )
        .unwrap());
        assert!(
            !canonical_physical_delta_closed(&before, &small, &quote(1.0), &quote(1.002), 0.0)
                .unwrap()
        );
        small.solution.as_mut().unwrap().particle_molality = None;
        assert!(
            canonical_physical_delta_closed(&before, &small, &quote(1.0), &quote(1.0), 0.0)
                .is_err()
        );
    }

    #[test]
    fn signed_gas_keeps_all_native_inner_passes() {
        let vessel = state();
        let evolved = Event::GasEvolved {
            vessel: vessel.id,
            species: SpeciesId::new("CO2"),
            moles: Moles(2e-8),
        };
        let absorbed = Event::GasAbsorbed {
            vessel: vessel.id,
            species: SpeciesId::new("CO2"),
            moles: Moles(1e-8),
        };
        let mut gas = BTreeMap::new();
        signed_external_gas(&vessel, &[evolved, absorbed], &mut gas).unwrap();
        assert_eq!(
            net_gas_events(&vessel, &gas),
            vec![Event::GasEvolved {
                vessel: vessel.id,
                species: SpeciesId::new("CO2"),
                moles: Moles(1e-8),
            }]
        );
    }

    #[test]
    fn bounded_driver_exhausts_and_restores_caller_on_unclosed_answers() {
        let mut vessel = state();
        vessel.pending_co2_transfer_mol = 5e-7;
        vessel.step_start = Some(kerotakis_core::vessel::StepStart::capture(&vessel));
        let original = serde_json::to_vec(&vessel).unwrap();
        let original_snapshot = vessel.step_start.clone();
        let mut calls: usize = 0;
        let failure = PhreeqcEquilibrator::solve_at_temperature_with(
            &mut vessel,
            |candidate, _prior_events, _certified_reentry, _forced_route| {
                calls += 1;
                candidate.free_proton = if calls.is_multiple_of(2) { 0.0 } else { 1e-9 };
                Ok(quote(0.0))
            },
        )
        .expect_err("alternating free-ion answers cannot close");
        assert!(matches!(failure, SolveError::NotConverged { .. }));
        assert_eq!(calls, MAX_CANONICAL_AQUEOUS_PASSES);
        assert_eq!(serde_json::to_vec(&vessel).unwrap(), original);
        assert_eq!(vessel.step_start, original_snapshot);
        assert_eq!(vessel.pending_co2_transfer_mol, 5e-7);
    }

    #[test]
    fn opaque_clock_owner_rejects_second_pass_mutation_and_restores_caller() {
        // Controlled answer sequence exercises the actual private driver,
        // not a native-chemistry prediction. The first answer owns its clock
        // carbon; the next answer changes only opaque recipe mass.
        let mut vessel = state();
        vessel.unresolved_materials.push(UnresolvedMaterialPortion {
            material: "whole_milk".into(),
            recipe_id: "household/whole-milk-surrogate".into(),
            recipe_version: 1,
            basis: MaterialBasis::MassFraction,
            amount: 12.0,
            enzyme_hydrolysis: None,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
        });
        vessel.pending_co2_transfer_mol = 2e-6;
        vessel.step_start = Some(kerotakis_core::vessel::StepStart::capture(&vessel));
        let original = serde_json::to_vec(&vessel).unwrap();
        let mut calls = 0;
        let error = PhreeqcEquilibrator::solve_at_temperature_with(
            &mut vessel,
            |candidate, _past, owner, _route| {
                calls += 1;
                let mut pass = quote(0.0);
                pass.component_certificate = ComponentCertificate::ClockWithOpaque;
                if calls == 1 {
                    assert_eq!(owner, ComponentCertificate::Uncertified);
                    candidate.deposit(SpeciesId::new("CO2(aq)"), Moles(2e-6), Phase::Aqueous);
                    pass.clock_co2_applied_mol = 2e-6;
                } else {
                    assert_eq!(owner, ComponentCertificate::ClockWithOpaque);
                    candidate.unresolved_materials[0].amount += 0.001;
                }
                Ok(pass)
            },
        )
        .expect_err("opaque mass cannot change during canonical reentry");
        assert!(matches!(error, SolveError::NotConverged { .. }));
        assert_eq!(calls, 2);
        assert_eq!(serde_json::to_vec(&vessel).unwrap(), original);
    }

    #[test]
    fn route_replay_discards_first_models_gas_and_clock_then_starts_from_original_owner() {
        // Controlled driver sequence, not a claim about native chemistry.
        let mut vessel = state();
        vessel.deposit(SpeciesId::new("CO2(aq)"), Moles(1e-8), Phase::Aqueous);
        vessel.pending_co2_transfer_mol = 2e-6;
        vessel.step_start = Some(kerotakis_core::vessel::StepStart::capture(&vessel));
        let original = vessel.clone();
        let mut calls = 0;
        let (events, _, closed, clock) = PhreeqcEquilibrator::solve_at_temperature_with(
            &mut vessel,
            |candidate, prior, certified_reentry, hint| {
                calls += 1;
                let mut pass = quote(0.0);
                match calls {
                    1 => {
                        assert_eq!(certified_reentry, ComponentCertificate::Uncertified);
                        assert_eq!(hint, FirstPoseHint::default());
                        candidate
                            .contents
                            .retain(|portion| portion.species.0 != "CO2(aq)");
                        candidate.deposit(SpeciesId::new("CO2(aq)"), Moles(2e-6), Phase::Aqueous);
                        pass.db_tag = "pitzer";
                        pass.clock_co2_applied_mol = 2e-6;
                        pass.events.push(Event::GasEvolved {
                            vessel: candidate.id,
                            species: SpeciesId::new("CO2"),
                            moles: Moles(1e-8),
                        });
                    }
                    2 => {
                        assert!(certified_reentry.is_certified());
                        assert_eq!(hint, FirstPoseHint::default());
                        assert_eq!(candidate.pending_co2_transfer_mol, 0.0);
                        assert_eq!(prior.len(), 1);
                        assert_eq!(candidate.step_start.as_ref().unwrap().gas_out.len(), 1);
                        // WATEQ was discovered only on the Pitzer-modified
                        // hypothetical state. This answer must be discarded.
                    }
                    3 => {
                        assert_eq!(certified_reentry, ComponentCertificate::Uncertified);
                        assert_eq!(hint.primary_route, Some("wateq4f"));
                        assert_eq!(hint.secondary, SecondaryFirstHint::Auto);
                        assert!(prior.is_empty());
                        assert_eq!(candidate.contents, original.contents);
                        assert_eq!(
                            candidate.pending_co2_transfer_mol,
                            original.pending_co2_transfer_mol
                        );
                        assert_eq!(candidate.step_start, original.step_start);
                        candidate.deposit(SpeciesId::new("CO2(aq)"), Moles(2e-6), Phase::Aqueous);
                        pass.clock_co2_applied_mol = 2e-6;
                    }
                    4 => {
                        assert!(certified_reentry.is_certified());
                        assert_eq!(hint, FirstPoseHint::default());
                        assert!(prior.is_empty());
                        assert_eq!(candidate.pending_co2_transfer_mol, 0.0);
                        assert_eq!(candidate.step_start.as_ref().unwrap().gas_out.len(), 1);
                    }
                    _ => panic!("replay exceeded the expected four controlled queries"),
                }
                Ok(pass)
            },
        )
        .unwrap();
        assert_eq!(calls, 4);
        assert!(closed);
        assert_eq!(clock, 2e-6);
        assert_eq!(vessel.pending_co2_transfer_mol, 0.0);
        assert_eq!(vessel.step_start, original.step_start);
        assert!(!events
            .iter()
            .any(|event| matches!(event, Event::GasEvolved { .. })));
    }

    #[test]
    fn resumed_seed_replay_discards_gas_and_clock_and_uses_original_owner() {
        // Controlled driver sequence, not a claim about native chemistry.
        let mut vessel = state();
        vessel.deposit(SpeciesId::new("CO2(aq)"), Moles(1e-8), Phase::Aqueous);
        vessel.pending_co2_transfer_mol = 2e-6;
        vessel.step_start = Some(kerotakis_core::vessel::StepStart::capture(&vessel));
        let original = vessel.clone();
        let mut calls = 0;
        let mut solve = |candidate: &mut Vessel,
                         prior: &[Event],
                         certified_reentry: ComponentCertificate,
                         hint: FirstPoseHint| {
            calls += 1;
            let mut pass = quote(0.0);
            match calls {
                1 => {
                    assert_eq!(certified_reentry, ComponentCertificate::Uncertified);
                    assert_eq!(hint, FirstPoseHint::default());
                    candidate
                        .contents
                        .retain(|portion| portion.species.0 != "CO2(aq)");
                    candidate.deposit(SpeciesId::new("CO2(aq)"), Moles(2e-6), Phase::Aqueous);
                    pass.db_tag = "pitzer";
                    pass.clock_co2_applied_mol = 2e-6;
                    pass.events.push(Event::GasEvolved {
                        vessel: candidate.id,
                        species: SpeciesId::new("CO2"),
                        moles: Moles(1e-8),
                    });
                }
                2 => {
                    assert!(certified_reentry.is_certified());
                    assert_eq!(hint, FirstPoseHint::default());
                    assert_eq!(candidate.pending_co2_transfer_mol, 0.0);
                    assert_eq!(prior.len(), 1);
                    assert_eq!(candidate.step_start.as_ref().unwrap().gas_out.len(), 1);
                    // WATEQ was discovered only on the Pitzer-modified
                    // hypothetical state. This answer must be discarded.
                }
                3 => {
                    assert_eq!(certified_reentry, ComponentCertificate::Uncertified);
                    assert_eq!(hint.primary_route, Some("wateq4f"));
                    assert_eq!(hint.secondary, SecondaryFirstHint::Auto);
                    assert!(prior.is_empty());
                    assert_eq!(candidate.contents, original.contents);
                    assert_eq!(
                        candidate.pending_co2_transfer_mol,
                        original.pending_co2_transfer_mol
                    );
                    assert_eq!(candidate.step_start, original.step_start);
                    candidate.deposit(SpeciesId::new("CO2(aq)"), Moles(2e-6), Phase::Aqueous);
                    pass.clock_co2_applied_mol = 2e-6;
                }
                4 => {
                    assert!(certified_reentry.is_certified());
                    assert_eq!(hint, FirstPoseHint::default());
                    assert!(prior.is_empty());
                    assert_eq!(candidate.pending_co2_transfer_mol, 0.0);
                    assert_eq!(candidate.step_start.as_ref().unwrap().gas_out.len(), 1);
                }
                _ => panic!("replay exceeded the expected four controlled queries"),
            }
            Ok(pass)
        };
        let seed = PhreeqcEquilibrator::first_pose_at_temperature_with(&vessel, |candidate| {
            solve(
                candidate,
                &[],
                ComponentCertificate::Uncertified,
                FirstPoseHint::default(),
            )
        })
        .unwrap();
        let (events, _, closed, clock) =
            PhreeqcEquilibrator::resume_first_pose_with(&mut vessel, seed, solve).unwrap();
        assert_eq!(calls, 4);
        assert!(closed);
        assert_eq!(clock, 2e-6);
        assert_eq!(vessel.pending_co2_transfer_mol, 0.0);
        assert_eq!(vessel.step_start, original.step_start);
        assert!(!events
            .iter()
            .any(|event| matches!(event, Event::GasEvolved { .. })));
    }

    #[test]
    fn route_oscillation_spends_the_same_global_eight_query_budget_and_rolls_back() {
        let mut vessel = state();
        vessel.pending_co2_transfer_mol = 5e-7;
        vessel.step_start = Some(kerotakis_core::vessel::StepStart::capture(&vessel));
        let original = serde_json::to_vec(&vessel).unwrap();
        let mut calls = 0;
        let mut active_route = "pitzer";
        let failure = PhreeqcEquilibrator::solve_at_temperature_with(
            &mut vessel,
            |candidate, _, certified_reentry, hint| {
                calls += 1;
                let tag = if certified_reentry.is_certified() {
                    if active_route == "pitzer" {
                        "wateq4f"
                    } else {
                        "pitzer"
                    }
                } else {
                    hint.primary_route.unwrap_or("pitzer")
                };
                if !certified_reentry.is_certified() {
                    active_route = tag;
                }
                candidate.solution.as_mut().unwrap().ionic_strength =
                    if tag == "pitzer" { 1.2 } else { 0.1 };
                let mut pass = quote(0.0);
                pass.db_tag = tag;
                Ok(pass)
            },
        )
        .expect_err("alternating routed models cannot spend a fresh budget on each replay");
        assert!(matches!(failure, SolveError::NotConverged { .. }));
        assert_eq!(calls, MAX_CANONICAL_AQUEOUS_PASSES);
        assert_eq!(serde_json::to_vec(&vessel).unwrap(), original);
    }

    #[test]
    fn of_two_models_that_name_each_other_the_valid_one_keeps_the_step() {
        // The strength decides: past 1 mol/kgw the dilute model is out.
        for (strength, kept) in [(1.2, "pitzer"), (0.6, "wateq4f")] {
            let mut vessel = state();
            let mut calls = 0;
            let mut answered = "";
            let (_, _, closed, _) = PhreeqcEquilibrator::solve_at_temperature_with(
                &mut vessel,
                |candidate, _, reentry, hint| {
                    calls += 1;
                    let tag = match (hint.primary_route, reentry.is_certified()) {
                        (Some(tag), _) => tag,
                        // The free choice is always the other one.
                        (None, true) if answered == "wateq4f" => "pitzer",
                        (None, _) => "wateq4f",
                    };
                    answered = tag;
                    candidate.solution.as_mut().unwrap().ionic_strength = strength;
                    let mut pass = quote(0.0);
                    pass.db_tag = tag;
                    Ok(pass)
                },
            )
            .unwrap();
            assert!(closed);
            assert_eq!(answered, kept, "{strength}");
            assert!(calls <= 6, "{calls}");
        }
    }

    fn secondary_provenance() -> kerotakis_core::vessel::SolventActivityProvenance {
        kerotakis_core::vessel::SolventActivityProvenance {
            dataset: "pitzer.dat".into(),
            model: "Pitzer".into(),
            dataset_phrase: None,
            model_phrase: None,
            water_activity: 0.9989,
            particle_molality: 0.06,
            ionic_strength: 0.03,
        }
    }

    fn secondary_answer(
        candidate: &mut Vessel,
        disposition: SecondaryDisposition,
        heat_j: f64,
    ) -> AqueousPass {
        candidate.solution.as_mut().unwrap().solvent_activity =
            (disposition == SecondaryDisposition::Accepted).then(secondary_provenance);
        let mut pass = quote(heat_j);
        pass.secondary_disposition = disposition;
        pass
    }

    #[test]
    fn auxiliary_floor_replay_discards_provisional_gas_clock_and_heat() {
        let mut vessel = state();
        vessel.pending_co2_transfer_mol = 2e-6;
        vessel.step_start = Some(kerotakis_core::vessel::StepStart::capture(&vessel));
        let original = vessel.clone();
        let mut calls = 0;
        let (events, heat, closed, clock) = PhreeqcEquilibrator::solve_at_temperature_with(
            &mut vessel,
            |candidate, prior, reentry, hint| {
                calls += 1;
                match calls {
                    1 => {
                        assert_eq!(reentry, ComponentCertificate::Uncertified);
                        assert!(prior.is_empty());
                        assert_eq!(hint, FirstPoseHint::default());
                        candidate.deposit(
                            SpeciesId::new("CO2(aq)"),
                            Moles(2e-6 - 1e-8),
                            Phase::Aqueous,
                        );
                        let mut pass =
                            secondary_answer(candidate, SecondaryDisposition::Accepted, 99.0);
                        pass.clock_co2_applied_mol = 2e-6;
                        pass.events.push(Event::GasEvolved {
                            vessel: candidate.id,
                            species: SpeciesId::new("CO2"),
                            moles: Moles(1e-8),
                        });
                        Ok(pass)
                    }
                    2 => {
                        assert_eq!(reentry, ComponentCertificate::Represented);
                        assert_eq!(prior.len(), 1);
                        assert_eq!(candidate.pending_co2_transfer_mol, 0.0);
                        Ok(secondary_answer(
                            candidate,
                            SecondaryDisposition::BelowInputFloor,
                            99.0,
                        ))
                    }
                    3 => {
                        assert_eq!(reentry, ComponentCertificate::Uncertified);
                        assert!(prior.is_empty());
                        assert_eq!(hint.secondary, SecondaryFirstHint::Skip);
                        assert_eq!(candidate.contents, original.contents);
                        assert_eq!(candidate.pending_co2_transfer_mol, 2e-6);
                        assert_eq!(candidate.step_start, original.step_start);
                        candidate.deposit(SpeciesId::new("CO2(aq)"), Moles(2e-6), Phase::Aqueous);
                        let mut pass = secondary_answer(
                            candidate,
                            SecondaryDisposition::SkippedForReplay,
                            0.0,
                        );
                        pass.clock_co2_applied_mol = 2e-6;
                        Ok(pass)
                    }
                    4 => {
                        assert_eq!(reentry, ComponentCertificate::Represented);
                        assert!(prior.is_empty());
                        assert_eq!(hint, FirstPoseHint::default());
                        Ok(secondary_answer(
                            candidate,
                            SecondaryDisposition::BelowInputFloor,
                            0.0,
                        ))
                    }
                    _ => panic!("secondary replay exceeded its four controlled poses"),
                }
            },
        )
        .expect("ordinary floor agrees after fresh owner replay");
        assert_eq!(calls, 4);
        assert!(closed);
        assert_eq!(heat, 0.0);
        assert_eq!(clock, 2e-6);
        assert_eq!(vessel.pending_co2_transfer_mol, 0.0);
        assert_eq!(vessel.step_start, original.step_start);
        assert!(!events
            .iter()
            .any(|event| matches!(event, Event::GasEvolved { .. })));
    }

    #[test]
    fn reverse_floor_replay_probes_only_first_pose_then_requires_ordinary_admission() {
        let mut vessel = state();
        let mut calls = 0;
        let (_, _, closed, _) = PhreeqcEquilibrator::solve_at_temperature_with(
            &mut vessel,
            |candidate, _, reentry, hint| {
                calls += 1;
                let disposition = match calls {
                    1 => {
                        assert_eq!(reentry, ComponentCertificate::Uncertified);
                        assert_eq!(hint, FirstPoseHint::default());
                        SecondaryDisposition::BelowInputFloor
                    }
                    2 => {
                        assert_eq!(reentry, ComponentCertificate::Represented);
                        assert_eq!(hint, FirstPoseHint::default());
                        SecondaryDisposition::Accepted
                    }
                    3 => {
                        assert_eq!(reentry, ComponentCertificate::Uncertified);
                        assert_eq!(hint.secondary, SecondaryFirstHint::Probe);
                        SecondaryDisposition::Accepted
                    }
                    4 => {
                        assert_eq!(reentry, ComponentCertificate::Represented);
                        assert_eq!(hint, FirstPoseHint::default());
                        SecondaryDisposition::Accepted
                    }
                    _ => panic!("secondary replay exceeded its four controlled poses"),
                };
                Ok(secondary_answer(candidate, disposition, 0.0))
            },
        )
        .expect("ordinary selector agrees with provisional probe");
        assert!(closed);
        assert_eq!(calls, 4);
        assert!(vessel.solution.as_ref().unwrap().solvent_activity.is_some());
    }

    #[test]
    fn auxiliary_other_declines_never_authorize_replay_and_floor_spends_global_cap() {
        for reason in [
            SecondaryDecline::AlreadyPrimary,
            SecondaryDecline::Unsupported,
            SecondaryDecline::MissingReadback,
            SecondaryDecline::EngineFailure,
            SecondaryDecline::InvalidResult,
            SecondaryDecline::BelowOutputParticleFloor,
        ] {
            assert_eq!(
                secondary_floor_replay(
                    SecondaryDisposition::Accepted,
                    SecondaryDisposition::Declined(reason)
                ),
                None
            );
            assert_eq!(
                secondary_floor_replay(
                    SecondaryDisposition::Declined(reason),
                    SecondaryDisposition::Accepted
                ),
                None
            );
        }
        let mut vessel = state();
        vessel.pending_co2_transfer_mol = 5e-7;
        vessel.step_start = Some(kerotakis_core::vessel::StepStart::capture(&vessel));
        let original = serde_json::to_vec(&vessel).unwrap();
        let mut calls: usize = 0;
        let error =
            PhreeqcEquilibrator::solve_at_temperature_with(&mut vessel, |candidate, _, _, hint| {
                calls += 1;
                let disposition = match calls {
                    1 => SecondaryDisposition::Accepted,
                    2 => SecondaryDisposition::BelowInputFloor,
                    3 => {
                        assert_eq!(hint.secondary, SecondaryFirstHint::Skip);
                        SecondaryDisposition::SkippedForReplay
                    }
                    _ => SecondaryDisposition::BelowInputFloor,
                };
                if calls >= 3 {
                    candidate.free_proton = if calls.is_multiple_of(2) { 1e-9 } else { 0.0 };
                }
                Ok(secondary_answer(candidate, disposition, 0.0))
            })
            .expect_err("discarded selector poses count against the same eight-pose cap");
        assert!(matches!(error, SolveError::NotConverged { .. }));
        assert_eq!(calls, MAX_CANONICAL_AQUEOUS_PASSES);
        assert_eq!(serde_json::to_vec(&vessel).unwrap(), original);
    }

    #[test]
    fn auxiliary_engine_or_capability_change_cannot_replay_or_commit() {
        for initial in [
            SecondaryDisposition::Accepted,
            SecondaryDisposition::BelowInputFloor,
        ] {
            for reason in [
                SecondaryDecline::EngineFailure,
                SecondaryDecline::Unsupported,
                SecondaryDecline::InvalidResult,
            ] {
                let mut vessel = state();
                let original = serde_json::to_vec(&vessel).unwrap();
                let mut calls = 0;
                let error = PhreeqcEquilibrator::solve_at_temperature_with(
                    &mut vessel,
                    |candidate, _, _, hint| {
                        assert_eq!(hint, FirstPoseHint::default());
                        calls += 1;
                        let disposition = if calls == 1 {
                            initial
                        } else {
                            SecondaryDisposition::Declined(reason)
                        };
                        Ok(secondary_answer(candidate, disposition, 0.0))
                    },
                )
                .expect_err("optional engine or model authority cannot change during reentry");
                assert!(matches!(error, SolveError::NotConverged { .. }));
                assert_eq!(calls, 2);
                assert_eq!(serde_json::to_vec(&vessel).unwrap(), original);
            }
        }
    }

    #[test]
    fn secondary_selected_output_mu_must_be_finite_and_nonnegative() {
        let read = |value: &str| {
            secondary_ionic_strength(&[
                vec!["pH".into(), "mu".into()],
                vec!["7".into(), value.into()],
            ])
        };
        assert_eq!(read("0"), Ok(0.0));
        assert_eq!(read("0.031"), Ok(0.031));
        for value in ["-0.01", "NaN", "inf", "-inf"] {
            assert_eq!(read(value), Err(SecondaryDecline::InvalidResult));
            assert_eq!(
                secondary_floor_replay(
                    SecondaryDisposition::Accepted,
                    SecondaryDisposition::Declined(SecondaryDecline::InvalidResult),
                ),
                None,
            );
        }
        assert_eq!(read("not-a-number"), Err(SecondaryDecline::InvalidResult));
        assert_eq!(
            secondary_ionic_strength(&[vec!["pH".into()], vec!["7".into()]]),
            Err(SecondaryDecline::MissingReadback)
        );
    }
}

#[cfg(test)]
mod gas_component_projection_tests {
    use super::*;
    use kerotakis_core::{
        material::MaterialBasis,
        vessel::{MaterialObject, MaterialObjectState, UnresolvedMaterialPortion},
        Grams, SurfaceModel, VesselId,
    };

    fn open_problem() -> Problem {
        Problem {
            kgw: 0.1,
            solvent_only: false,
            clock_co2_applied_mol: 0.0,
            h2s_parcel_applied_mol: 0.0,
            nh3_parcel_applied_mol: 0.0,
            totals: vec![
                ("Na".into(), 0.02),
                ("Acetate".into(), 0.005),
                ("C".into(), 0.02),
            ],
            phases: vec![("CO2(g)".into(), 0.0, 0.0)],
            gases: vec![],
            external_gases: vec![ExternalGas {
                phase: "CO2(g)".into(),
                species: "CO2".into(),
                initial_moles: 0.0,
                kind: ExternalGasKind::Reservoir,
            }],
            surfaces: vec![],
            exchanges: vec![],
            solid_solutions: vec![],
            elements: vec!["Na".into(), "Acetate".into(), "C".into()],
        }
    }

    #[test]
    fn secondary_finite_dose_witness_is_bound_to_source_and_consumed_gas() {
        let mut after = Vessel::new(VesselId(0), "certified uptake fixture");
        let mut problem = open_problem();
        problem.clock_co2_applied_mol = -0.001;
        problem.external_gases[0].kind = ExternalGasKind::Dose;
        problem.external_gases[0].initial_moles = 0.002;
        let witness = CertifiedFiniteCo2Uptake {
            vessel: after.id,
            initial_moles_bits: 0.002_f64.to_bits(),
            clock_applied_bits: (-0.001_f64).to_bits(),
        };
        assert!(witness.matches(&after, &problem));
        for change in 0..4 {
            let mut wrong = problem.clone();
            match change {
                0 => wrong.external_gases[0].initial_moles *= 2.0,
                1 => wrong.clock_co2_applied_mol = 0.001,
                2 => wrong.external_gases[0].species = "NH3".into(),
                _ => wrong.external_gases.push(wrong.external_gases[0].clone()),
            }
            assert!(!witness.matches(&after, &wrong));
        }
        after.deposit(SpeciesId::new("CO2"), Moles(0.002), Phase::Gas);
        assert!(!witness.matches(&after, &problem));
        after.contents.clear();
        after.id = VesselId(1);
        assert!(!witness.matches(&after, &problem));
    }

    fn readback(carbon: f64) -> Vec<(String, f64)> {
        vec![
            ("Na".into(), 0.02 + 1e-10),
            ("Acetate".into(), 0.005 - 2e-10),
            ("C".into(), carbon),
        ]
    }

    fn exhausted_co2_problem(input_carbon: f64, reservoir_initial: f64) -> Problem {
        Problem {
            kgw: 0.0997,
            solvent_only: false,
            clock_co2_applied_mol: 0.0,
            h2s_parcel_applied_mol: 0.0,
            nh3_parcel_applied_mol: 0.0,
            totals: vec![("C".into(), input_carbon)],
            phases: vec![("CO2(g)".into(), 0.0, -12.0)],
            gases: vec![],
            external_gases: vec![ExternalGas {
                phase: "CO2(g)".into(),
                species: "CO2".into(),
                initial_moles: reservoir_initial,
                kind: ExternalGasKind::Reservoir,
            }],
            surfaces: vec![],
            exchanges: vec![],
            solid_solutions: vec![],
            elements: vec!["C".into()],
        }
    }

    fn project(
        vessel: &Vessel,
        problem: &Problem,
        new_ions: &mut Vec<(String, f64)>,
        new_phases: &[(String, f64)],
        new_gases: &[(String, String, f64)],
        certified_reentry: bool,
    ) -> Result<bool, SolveError> {
        let mut phases = new_phases.to_vec();
        super::project_gas_aware_components(
            vessel,
            problem,
            new_ions,
            &mut phases,
            new_gases,
            if certified_reentry {
                ComponentCertificate::ClockWithOpaque
            } else {
                ComponentCertificate::Uncertified
            },
            false,
        )
    }

    /// Silver nitrate + ammonia in an open beaker (corpus C): the
    /// ammonia film parcel is spent from N(-3) while nitrate's N(5) is an
    /// independent, unchanged owner. Two valences of one element must not
    /// by themselves refuse the certified projection (they did after the
    /// NH3 vent of #901, failing every later solve of the vessel).
    fn ammonia_nitrate_problem() -> Problem {
        Problem {
            kgw: 0.005,
            solvent_only: false,
            clock_co2_applied_mol: 0.0,
            h2s_parcel_applied_mol: 0.0,
            nh3_parcel_applied_mol: -2.0e-4,
            totals: vec![
                ("Ag".into(), 2.0e-4),
                ("Cl".into(), 2.0e-4),
                ("Na".into(), 2.0e-4),
                ("N(-3)".into(), 4.8e-3),
                ("N(5)".into(), 2.0e-4),
            ],
            phases: vec![],
            gases: vec![],
            external_gases: vec![],
            surfaces: vec![],
            exchanges: vec![],
            solid_solutions: vec![],
            elements: vec![
                "Ag".into(),
                "Cl".into(),
                "Na".into(),
                "N(-3)".into(),
                "N(5)".into(),
            ],
        }
    }

    #[test]
    fn two_valences_of_one_element_project_per_valence_key() {
        let vessel = Vessel::new(VesselId(0), "open beaker");
        let problem = ammonia_nitrate_problem();
        let mut ions: Vec<(String, f64)> = problem
            .totals
            .iter()
            .map(|(key, amount)| (key.clone(), amount * (1.0 + 1e-9)))
            .collect();
        assert!(project(&vessel, &problem, &mut ions, &[], &[], false).unwrap());
        for ((key, projected), (_, target)) in ions.iter().zip(&problem.totals) {
            assert!(
                (projected - target).abs() <= target * 1e-15,
                "{key}: {projected} vs {target}"
            );
        }
        // Each valence still closes on its own: nitrogen read back in the
        // wrong valence is a lost component, not a residue to rescale.
        let mut moved = problem.totals.clone();
        moved[3].1 -= 1e-4;
        moved[4].1 += 1e-4;
        assert!(project(&vessel, &problem, &mut moved, &[], &[], false).is_err());
    }

    #[test]
    fn gas_transfer_of_an_element_held_in_two_valences_still_declines() {
        let vessel = Vessel::new(VesselId(0), "open beaker");
        let mut problem = ammonia_nitrate_problem();
        problem.nh3_parcel_applied_mol = 0.0;
        problem.phases = vec![("NH3(g)".into(), 0.0, -8.0)];
        problem.external_gases = vec![ExternalGas {
            phase: "NH3(g)".into(),
            species: "NH3".into(),
            initial_moles: 0.0,
            kind: ExternalGasKind::Reservoir,
        }];
        let mut ions = problem.totals.clone();
        assert!(!project(
            &vessel,
            &problem,
            &mut ions,
            &[("NH3(g)".into(), 0.0)],
            &[],
            false
        )
        .unwrap());
    }

    fn reservoir_problem() -> Problem {
        Problem {
            kgw: 0.10949,
            solvent_only: false,
            clock_co2_applied_mol: 0.0,
            h2s_parcel_applied_mol: 0.0,
            nh3_parcel_applied_mol: 0.0,
            totals: vec![("C".into(), 0.03774), ("Na".into(), 0.07548)],
            phases: vec![("CO2(g)".into(), 0.0, -3.408)],
            gases: vec![],
            external_gases: vec![ExternalGas {
                phase: "CO2(g)".into(),
                species: "CO2".into(),
                initial_moles: 0.0,
                kind: ExternalGasKind::Reservoir,
            }],
            surfaces: vec![],
            exchanges: vec![],
            solid_solutions: vec![],
            elements: vec!["C".into(), "Na".into()],
        }
    }

    fn reservoir_vessel() -> Vessel {
        let mut vessel = Vessel::new(VesselId(0), "open optical reporter mechanism");
        vessel.deposit(SpeciesId::new("water"), Moles(6.0), Phase::Liquid);
        vessel.deposit(SpeciesId::new("Na+"), Moles(0.07548), Phase::Aqueous);
        vessel.deposit(SpeciesId::new("CO3-2"), Moles(0.03774), Phase::Aqueous);
        vessel.deposit(
            SpeciesId::new("anthocyanin"),
            Moles(6.690_753_378_830_455e-6),
            Phase::Aqueous,
        );
        vessel.unresolved_materials.push(UnresolvedMaterialPortion {
            material: "red_cabbage_juice".into(),
            recipe_id: "household/red-cabbage-juice-surrogate".into(),
            recipe_version: 1,
            basis: MaterialBasis::MassFraction,
            amount: 0.197,
            enzyme_hydrolysis: None,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
        });
        vessel
    }

    #[test]
    fn reservoir_opaque_owner_requires_explicit_native_opt_in_and_keeps_clock_distinct() {
        // Source eligibility and shared projector controls, not mock chemistry.
        let vessel = reservoir_vessel();
        let problem = reservoir_problem();
        assert!(reservoir_opaque_component_owner(
            &vessel,
            &problem,
            ComponentCertificate::Uncertified,
        ));
        assert!(reservoir_opaque_component_owner(
            &vessel,
            &problem,
            ComponentCertificate::ReservoirWithOpaque,
        ));
        assert!(!reservoir_opaque_component_owner(
            &vessel,
            &problem,
            ComponentCertificate::ClockWithOpaque,
        ));
        let mut ions = problem.totals.clone();
        let mut phases = vec![("CO2(g)".into(), 0.0)];
        assert!(!project_gas_aware_components(
            &vessel,
            &problem,
            &mut ions,
            &mut phases,
            &[],
            ComponentCertificate::Uncertified,
            false,
        )
        .unwrap());
        assert!(project_gas_aware_components(
            &vessel,
            &problem,
            &mut ions,
            &mut phases,
            &[],
            ComponentCertificate::Uncertified,
            true,
        )
        .unwrap());

        let mut changed = vessel.clone();
        changed
            .contents
            .iter_mut()
            .find(|p| p.species.0 == "anthocyanin")
            .unwrap()
            .phase = Phase::Solid;
        assert!(!reservoir_opaque_component_owner(
            &changed,
            &problem,
            ComponentCertificate::Uncertified,
        ));
        changed = vessel.clone();
        changed.deposit(
            SpeciesId::new("gluconic_acid"),
            Moles(0.001),
            Phase::Aqueous,
        );
        assert!(!reservoir_opaque_component_owner(
            &changed,
            &problem,
            ComponentCertificate::Uncertified,
        ));
        // A neutral sugar changes nothing about the solution's protons.
        changed = vessel.clone();
        changed.deposit(SpeciesId::new("sucrose"), Moles(0.001), Phase::Aqueous);
        assert!(reservoir_opaque_component_owner(
            &changed,
            &problem,
            ComponentCertificate::ReservoirWithOpaque,
        ));
        changed = vessel.clone();
        changed.deposit(
            SpeciesId::new("methyl_orange"),
            Moles(0.001),
            Phase::Aqueous,
        );
        assert!(!reservoir_opaque_component_owner(
            &changed,
            &problem,
            ComponentCertificate::Uncertified,
        ));
        changed = vessel.clone();
        changed.pending_co2_transfer_mol = 2e-6;
        assert!(!reservoir_opaque_component_owner(
            &changed,
            &problem,
            ComponentCertificate::Uncertified,
        ));
        let mut dose = problem.clone();
        dose.external_gases[0].kind = ExternalGasKind::Dose;
        assert!(!reservoir_opaque_component_owner(
            &vessel,
            &dose,
            ComponentCertificate::Uncertified,
        ));
        let mut unreviewed = problem.clone();
        unreviewed.external_gases[0].species = "HBr".into();
        assert!(!reservoir_opaque_component_owner(
            &vessel,
            &unreviewed,
            ComponentCertificate::Uncertified,
        ));
        let mut missing = problem.clone();
        missing.external_gases.clear();
        assert!(!reservoir_opaque_component_owner(
            &vessel,
            &missing,
            ComponentCertificate::Uncertified,
        ));
    }

    #[test]
    fn milk_and_culture_recipe_components_have_derived_owners_or_are_explicitly_opaque() {
        let milk = kerotakis_core::material::lookup("whole_milk", None).expect("milk recipe");
        let expanded = milk.expand(103.0, 0).expect("100 mL milk expansion");
        let components: BTreeSet<_> = expanded
            .components
            .iter()
            .map(|component| component.species_id.as_str())
            .collect();
        assert_eq!(
            components,
            BTreeSet::from([
                "water",
                "K+",
                "Na+",
                "Ca+2",
                "Cl-",
                "H2PO4-",
                "C6H5O7-3",
                "octacalcium_phosphate",
            ])
        );
        for key in components.into_iter().chain(["lactic_acid", "lactate"]) {
            assert!(derived::role(key).is_some(), "{key} needs a native owner");
        }
        assert!(expanded.unresolved_amount > 0.0);
        let culture = kerotakis_core::material::lookup("yoghurt_culture", None)
            .expect("starter culture recipe");
        let expanded_culture = culture.expand(1.0, 0).expect("one gram culture");
        assert!(expanded_culture.components.is_empty());
        assert!(expanded_culture.unresolved_amount > 0.0);
    }

    #[test]
    fn opaque_owner_is_clock_only_and_requires_every_represented_component() {
        let mut vessel = Vessel::new(VesselId(0), "known serum plus opaque recipe");
        vessel.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        vessel.deposit(SpeciesId::new("Na+"), Moles(0.02), Phase::Aqueous);
        vessel.unresolved_materials.push(UnresolvedMaterialPortion {
            material: "whole_milk".into(),
            recipe_id: "household/whole-milk-surrogate".into(),
            recipe_version: 1,
            basis: MaterialBasis::MassFraction,
            amount: 12.0,
            enzyme_hydrolysis: None,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
        });
        let mut problem = open_problem();
        let mut ions = readback(0.02 + 1e-10);
        assert!(!project(&vessel, &problem, &mut ions, &[], &[], false,).unwrap());
        problem.clock_co2_applied_mol = 1e-6;
        assert!(opaque_clock_component_owner(
            &vessel,
            &problem,
            ComponentCertificate::Uncertified
        ));
        let mut ions = readback(0.02 + 1e-10);
        assert!(project(
            &vessel,
            &problem,
            &mut ions,
            &[("CO2(g)".into(), 0.0)],
            &[],
            false,
        )
        .unwrap());
        problem.clock_co2_applied_mol = 0.0;
        assert!(opaque_clock_component_owner(
            &vessel,
            &problem,
            ComponentCertificate::ClockWithOpaque
        ));
        assert!(!opaque_clock_component_owner(
            &vessel,
            &problem,
            ComponentCertificate::Uncertified
        ));

        problem.clock_co2_applied_mol = 1e-6;
        vessel.deposit(
            SpeciesId::new("unmapped_reactive_ion"),
            Moles(0.001),
            Phase::Aqueous,
        );
        assert!(!opaque_clock_component_owner(
            &vessel,
            &problem,
            ComponentCertificate::Uncertified
        ));
        vessel
            .contents
            .retain(|portion| portion.species.0 != "unmapped_reactive_ion");
        // The registered ionic gap is a dye: methyl orange is a sodium salt
        // with a real formula and no derived role on the routed datasets.
        assert!(species::lookup_key("methyl_orange").is_some());
        assert!(derived::role("methyl_orange").is_none());
        vessel.deposit(
            SpeciesId::new("methyl_orange"),
            Moles(0.001),
            Phase::Aqueous,
        );
        assert!(!opaque_clock_component_owner(
            &vessel,
            &problem,
            ComponentCertificate::Uncertified
        ));
        let mut ions = readback(0.02 + 1e-10);
        assert!(!project(&vessel, &problem, &mut ions, &[], &[], false,).unwrap());
        vessel
            .contents
            .retain(|portion| portion.species.0 != "methyl_orange");
        problem.external_gases[0].kind = ExternalGasKind::Dose;
        let mut ions = readback(0.02 + 1e-10);
        assert!(!project(&vessel, &problem, &mut ions, &[], &[], false,).unwrap());
        problem.external_gases[0].kind = ExternalGasKind::Reservoir;
        problem.surfaces.push(SurfaceSites {
            label: "unsupported interface".into(),
            model: SurfaceModel::HydrousFerricOxide,
            mass: Grams(0.09),
            specific_area_m2_per_g: 600.0,
            strong_capacity: Moles(5e-6),
            weak_capacity: Moles(2e-4),
            occupancy: vec![],
            water_release: Moles(0.0),
        });
        let mut ions = readback(0.02 + 1e-10);
        assert!(!project(&vessel, &problem, &mut ions, &[], &[], false,).unwrap());
        problem.surfaces.clear();
        vessel.material_objects.push(MaterialObject {
            material: "prepared spectator".into(),
            recipe_id: "test/prepared".into(),
            recipe_version: 1,
            mass_g: 1.0,
            components: vec![],
            state: MaterialObjectState::default(),
        });
        let mut ions = readback(0.02 + 1e-10);
        assert!(!project(&vessel, &problem, &mut ions, &[], &[], false,).unwrap());
        vessel.material_objects.clear();
        vessel.unresolved_materials[0].amount = f64::NAN;
        assert!(!opaque_clock_component_owner(
            &vessel,
            &problem,
            ComponentCertificate::Uncertified
        ));
    }

    #[test]
    fn plant_clock_projection_separates_aqueous_carbon_pigment_and_finite_dose() {
        let mut vessel = Vessel::new(VesselId(0), "aqueous carbon beside plant stock");
        vessel.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        vessel.deposit(SpeciesId::new("CO2(aq)"), Moles(0.003), Phase::Aqueous);
        vessel.deposit(SpeciesId::new("cellulose"), Moles(0.001), Phase::Solid);
        vessel.deposit(SpeciesId::new("glucose"), Moles(0.001), Phase::Aqueous);
        vessel.deposit(SpeciesId::new("chlorophyll"), Moles(0.001), Phase::Solid);
        vessel.unresolved_materials.push(UnresolvedMaterialPortion {
            material: "leaf".into(),
            recipe_id: "plant/green-leaf".into(),
            recipe_version: 1,
            basis: MaterialBasis::MassFraction,
            amount: 0.088,
            enzyme_hydrolysis: None,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
        });
        vessel.pending_co2_transfer_mol = -0.001;
        let problem = partition(&vessel).expect("aqueous carbon and water");
        assert_eq!(problem.clock_co2_applied_mol, -0.001);
        assert!(
            problem
                .external_gases
                .iter()
                .all(|gas| gas.kind == ExternalGasKind::Reservoir),
            "an exhausted dose has no surviving finite gas owner"
        );
        assert!(problem.gases.is_empty());
        let phases: Vec<_> = problem
            .phases
            .iter()
            .map(|(name, initial, _)| (name.clone(), *initial))
            .collect();
        assert_eq!(problem.totals, vec![("C".into(), 0.002)]);
        // Neither chlorophyll's C/Mg/N nor sugar/fibre C may enter native
        // totals. A numerical readback residue can be projected only onto
        // the already clock-adjusted aqueous target.
        let mut ions = vec![("C".into(), 0.002 + 1e-11)];
        assert!(project(&vessel, &problem, &mut ions, &phases, &[], false).unwrap());
        assert_eq!(amount(&ions, "C"), 0.002);
        let mut double_count = vec![("C".into(), 0.003)];
        assert!(project(&vessel, &problem, &mut double_count, &phases, &[], false).is_err());
        vessel.deposit(SpeciesId::new("CO2"), Moles(0.001), Phase::Gas);
        let remaining_dose = partition(&vessel).expect("finite gas dose");
        assert!(remaining_dose
            .external_gases
            .iter()
            .any(|gas| gas.kind == ExternalGasKind::Dose));
        let phases: Vec<_> = remaining_dose
            .phases
            .iter()
            .map(|(phase, _, _)| (phase.clone(), 0.0))
            .collect();
        let mut absorbed = vec![("C".into(), 0.003 + 1e-11)];
        assert!(project(&vessel, &remaining_dose, &mut absorbed, &phases, &[], false).unwrap());
        assert_eq!(absorbed, vec![("C".into(), 0.003)]);
        // A dose cannot erase the signed clock export or be counted twice.
        let mut double_count = vec![("C".into(), 0.004)];
        assert!(project(
            &vessel,
            &remaining_dose,
            &mut double_count,
            &phases,
            &[],
            false
        )
        .is_err());
        vessel.unresolved_materials[0].recipe_version = u32::MAX;
        assert!(!finite_clock_co2_dose(
            &vessel,
            &remaining_dose,
            ComponentCertificate::Uncertified
        ));
    }

    #[test]
    fn clock_overdraw_cannot_be_admitted_by_opaque_owner() {
        let mut vessel = Vessel::new(VesselId(0), "clock overdraw");
        vessel.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        vessel.deposit(SpeciesId::new("Na+"), Moles(1e-4), Phase::Aqueous);
        vessel.deposit(SpeciesId::new("HCO3-"), Moles(1e-4), Phase::Aqueous);
        vessel.unresolved_materials.push(UnresolvedMaterialPortion {
            material: "whole_milk".into(),
            recipe_id: "household/whole-milk-surrogate".into(),
            recipe_version: 1,
            basis: MaterialBasis::MassFraction,
            amount: 12.0,
            enzyme_hydrolysis: None,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
        });
        vessel.pending_co2_transfer_mol = 2e-6;
        let supported = partition(&vessel).expect("represented carbonate and water");
        assert!(validate_clock_boundary(&vessel, Some(&supported)).is_ok());
        assert!(opaque_clock_component_owner(
            &vessel,
            &supported,
            ComponentCertificate::Uncertified
        ));
        vessel.pending_co2_transfer_mol = -1e-3;
        let problem = partition(&vessel).expect("represented carbonate and water");
        assert!(validate_clock_boundary(&vessel, Some(&problem)).is_err());
    }

    #[test]
    fn clock_only_component_projection_requires_typed_first_or_reentry_owner() {
        let vessel = Vessel::new(VesselId(0), "clock-only projection");
        let mut problem = open_problem();
        problem.phases.clear();
        problem.external_gases.clear();
        let mut first = readback(0.02 + 1e-10);
        problem.clock_co2_applied_mol = 1e-6;
        assert!(project(&vessel, &problem, &mut first, &[], &[], false,).unwrap());
        assert!((amount(&first, "C") - 0.02).abs() < 1e-16);

        problem.clock_co2_applied_mol = 0.0;
        let mut ordinary = readback(0.02 + 1e-10);
        assert!(!project(&vessel, &problem, &mut ordinary, &[], &[], false,).unwrap());
        assert!(project(&vessel, &problem, &mut ordinary, &[], &[], true,).unwrap());
        let mut invalid = readback(0.021);
        assert!(project(&vessel, &problem, &mut invalid, &[], &[], true,).is_err());
    }

    fn amount(ions: &[(String, f64)], key: &str) -> f64 {
        ions.iter()
            .find(|(candidate, _)| candidate == key)
            .unwrap()
            .1
    }

    #[test]
    fn reservoir_out_and_in_preserve_independent_native_components() {
        let vessel = Vessel::new(VesselId(0), "pure bookkeeping");
        let problem = open_problem();
        let mut outward = readback(0.015 + 3e-10);
        assert!(project(
            &vessel,
            &problem,
            &mut outward,
            &[("CO2(g)".into(), 0.005)],
            &[],
            false,
        )
        .unwrap());
        assert!((amount(&outward, "Na") - 0.02).abs() < 1e-16);
        assert!((amount(&outward, "Acetate") - 0.005).abs() < 1e-16);
        assert!((amount(&outward, "C") - 0.015).abs() < 1e-16);

        let mut inward = vec![
            ("Na".into(), 0.02),
            ("Acetate".into(), 0.005),
            ("C".into(), 0.023 + 4e-10),
        ];
        assert!(project(
            &vessel,
            &problem,
            &mut inward,
            &[("CO2(g)".into(), -0.003)],
            &[],
            false,
        )
        .unwrap());
        assert!((amount(&inward, "C") - 0.023).abs() < 1e-16);
        assert!((amount(&inward, "Acetate") - 0.005).abs() < 1e-16);
    }

    /// Water takes a trace of electrons from iron(II) in the solve; the couple
    /// gets them back. A real loss is not papered over.
    #[test]
    fn electrons_a_trace_of_hydrogen_took_go_back_to_the_metal() {
        let targets: BTreeMap<String, f64> =
            [("Fe(2)".to_string(), 9e-4), ("Fe(3)".to_string(), 1e-4)].into();
        let bases: BTreeSet<String> = ["Fe".to_string()].into();
        for (lost, kept) in [(1.6e-10, true), (-3e-10, true), (1e-6, false)] {
            let mut ions = vec![
                ("Fe(2)".to_string(), 9e-4 - lost),
                ("Fe(3)".to_string(), 1e-4 + lost),
                ("Na".to_string(), 1e-3),
            ];
            super::return_electrons_from_water(&targets, &bases, &mut ions, &mut [], 0.1);
            let off = (ions[0].1 - 9e-4).abs();
            assert_eq!(off < 1e-15, kept, "{lost}: {off}");
            assert!((ions[0].1 + ions[1].1 - 1e-3).abs() < 1e-15);
            assert_eq!(ions[2].1, 1e-3);
        }
        // The solve used up the last trace of iron(III): it comes back.
        let traces: BTreeMap<String, f64> =
            [("Fe(2)".to_string(), 1e-3), ("Fe(3)".to_string(), 1e-8)].into();
        let mut ions = vec![("Fe(2)".to_string(), 1e-3 + 1e-8)];
        super::return_electrons_from_water(&traces, &bases, &mut ions, &mut [], 0.1);
        assert_eq!(ions[1].0, "Fe(3)");
        assert!((ions[1].1 - 1e-8).abs() < 1e-18 && (ions[0].1 - 1e-3).abs() < 1e-15);
        // The hydroxide took more iron(III) than there was: it gives it back.
        let targets: BTreeMap<String, f64> =
            [("Fe(2)".to_string(), 1e-3), ("Fe(3)".to_string(), -1e-10)].into();
        let mut ions = vec![
            ("Fe(2)".to_string(), 1e-3 - 1.5e-10),
            ("Fe(3)".to_string(), 5e-11),
        ];
        let mut solids = vec![("Ferrihydrite".to_string(), 3e-5)];
        super::return_electrons_from_water(&targets, &bases, &mut ions, &mut solids, 0.1);
        assert!((ions[0].1 - 1e-3).abs() < 1e-15, "{:?}", ions);
        assert_eq!(ions[1].1, 5e-11);
        assert!((solids[0].1 - (3e-5 - 1.5e-10)).abs() < 1e-16);
    }

    #[test]
    fn exhausted_registered_reservoir_closes_only_gas_amount_at_native_precision() {
        // Frozen aq-064 target from the saved capture: native dissolved C is
        // exactly zero while the external CO2 reservoir carries the residue.
        let residual = 1.806_367_555_534_649_2e-14;
        let input = 0.034_050_065_360_08;
        let raw_gas_out = input - residual;
        let problem = exhausted_co2_problem(input, 0.0);
        let vessel = Vessel::new(VesselId(0), "exhausted CO2 endpoint");
        let mut ions = vec![("C".into(), 0.0)];
        let mut phases = vec![("CO2(g)".into(), raw_gas_out)];
        let original_endpoint =
            problem.totals[0].1 + problem.external_gases[0].initial_moles - phases[0].1;
        assert!((original_endpoint - residual).abs() < 1e-17);

        assert!(super::project_gas_aware_components(
            &vessel,
            &problem,
            &mut ions,
            &mut phases,
            &[],
            ComponentCertificate::Uncertified,
            false,
        )
        .unwrap());
        assert_eq!(ions, vec![("C".into(), 0.0)]);
        assert!(phases[0].1 > raw_gas_out, "outward flow remains outward");
        let constrained =
            problem.totals[0].1 + problem.external_gases[0].initial_moles - phases[0].1;
        assert!(constrained.abs() <= 1e-14, "{constrained:.17e}");
        assert!(phases[0].1.is_finite() && phases[0].1 >= 0.0);

        let co2 = species::lookup_key("CO2").expect("registered neutral gas");
        let formula = kerotakis_core::stoich::parse_formula(co2.formula).unwrap();
        assert_eq!(formula.charge, 0.0);
        let moved_gas = phases[0].1 - raw_gas_out;
        for count in formula.counts.values() {
            assert!((moved_gas * *count).abs() <= 1e-10);
        }
        assert!((moved_gas * formula.charge).abs() <= 1e-10);
    }

    #[test]
    fn exhausted_endpoint_requires_one_outward_registered_reservoir_only() {
        let residual = 1.806_367_555_534_649_2e-14;
        let input = 0.034_050_065_360_08;
        let raw_gas_out = input - residual;
        let vessel = Vessel::new(VesselId(0), "endpoint negative witnesses");

        let assert_no_correction =
            |problem: Problem, phases: Vec<(String, f64)>, ions: &mut Vec<(String, f64)>| {
                assert!(super::exhausted_reservoir_endpoint_correction(
                    &vessel, &problem, ions, &phases,
                )
                .is_none());
            };

        let mut ions = vec![("C".into(), 0.0)];
        let mut dose = exhausted_co2_problem(input, 0.0);
        dose.external_gases[0].kind = ExternalGasKind::Dose;
        assert_no_correction(dose, vec![("CO2(g)".into(), raw_gas_out)], &mut ions);
        let mut dose = exhausted_co2_problem(input, 0.0);
        dose.external_gases[0].kind = ExternalGasKind::Dose;
        let phases = vec![("CO2(g)".into(), raw_gas_out)];
        assert!(!project(&vessel, &dose, &mut ions, &phases, &[], false).unwrap());

        let mut ions = vec![("C".into(), 0.0)];
        let mut competing_gas = exhausted_co2_problem(input, 0.0);
        competing_gas.external_gases.push(ExternalGas {
            phase: "HBr(g)".into(),
            species: "HBr".into(),
            initial_moles: 0.0,
            kind: ExternalGasKind::Reservoir,
        });
        assert_no_correction(
            competing_gas,
            vec![("CO2(g)".into(), raw_gas_out)],
            &mut ions,
        );

        let mut ions = vec![("C".into(), 0.0)];
        let mut competing_mineral = exhausted_co2_problem(input, 0.0);
        competing_mineral.phases.push(("Calcite".into(), 0.0, 0.0));
        assert_no_correction(
            competing_mineral,
            vec![("CO2(g)".into(), raw_gas_out), ("Calcite".into(), 0.0)],
            &mut ions,
        );

        let mut ions = vec![("C".into(), 0.0)];
        let too_large = exhausted_co2_problem(input + 2e-10, 0.0);
        let correction = too_large.totals[0].1 - raw_gas_out;
        assert!(correction > 1e-10);
        assert_no_correction(too_large, vec![("CO2(g)".into(), raw_gas_out)], &mut ions);

        let mut ions = vec![("C".into(), 0.0)];
        let insufficient_precision = exhausted_co2_problem(1e-13, 0.0);
        assert_no_correction(
            insufficient_precision,
            vec![("CO2(g)".into(), 5e-14)],
            &mut ions,
        );

        let mut ions = vec![("C".into(), 0.0), ("Na".into(), 1e-6)];
        let problem = exhausted_co2_problem(input, 0.0);
        let mut phases = vec![("CO2(g)".into(), raw_gas_out)];
        assert!(!super::project_gas_aware_components(
            &vessel,
            &problem,
            &mut ions,
            &mut phases,
            &[],
            ComponentCertificate::Uncertified,
            false,
        )
        .unwrap());
        assert_eq!(phases[0].1, raw_gas_out, "declined projection is atomic");

        let inward_problem = exhausted_co2_problem(input, input + 1e-6);
        let inward = vec![("CO2(g)".into(), 1e-6)];
        let mut inward_ions = vec![("C".into(), 0.0)];
        assert_no_correction(inward_problem, inward, &mut inward_ions);

        let mut ions = vec![("C".into(), -1e-30)];
        let mut valid = exhausted_co2_problem(input, 0.0);
        let mut phases = vec![("CO2(g)".into(), raw_gas_out)];
        assert!(super::project_gas_aware_components(
            &vessel,
            &valid,
            &mut ions,
            &mut phases,
            &[],
            ComponentCertificate::Uncertified,
            false,
        )
        .is_err());
        valid.external_gases[0].initial_moles = f64::NAN;
        let ions = vec![("C".into(), 0.0)];
        assert!(
            exhausted_reservoir_endpoint_correction(&vessel, &valid, &ions, &phases,).is_none()
        );
    }

    #[test]
    fn raw_analytical_components_cannot_hide_invalid_valence_readback() {
        for key in ["Na", "C", "N(-3)", "N(5)", "m_HCO3-", "m_H2CO3"] {
            for raw in [-1e-30, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                assert!(checked_component_readback(key, raw).is_err());
            }
            for raw in [0.0, 1e-30, 0.02] {
                assert_eq!(checked_component_readback(key, raw).unwrap(), raw);
            }
        }
    }

    #[test]
    fn certified_components_require_complete_native_protonation() {
        let ions = vec![("N(-3)".into(), 0.01)];
        assert!(certify_projected_protonation(&ions, &BTreeMap::new()).is_err());
        let mut fractions = BTreeMap::from([("N(-3)".into(), vec![("NH3", 0.25), ("NH4+", 0.75)])]);
        assert!(certify_projected_protonation(&ions, &fractions).is_ok());
        fractions.get_mut("N(-3)").unwrap().pop();
        assert!(certify_projected_protonation(&ions, &fractions).is_err());
        fractions.insert("N(-3)".into(), vec![("NH3", f64::NAN), ("NH4+", 1.0)]);
        assert!(certify_projected_protonation(&ions, &fractions).is_err());
    }

    #[test]
    fn declared_native_alias_multiplicity_preserves_all_keyed_fractions() {
        let ions = vec![("C".into(), 0.02)];
        // Synthetic shares test mapping semantics, not a measured distribution.
        let shares = vec![
            ("CO2(aq)", 0.2),
            ("CO2(aq)", 0.1),
            ("HCO3-", 0.3),
            ("CO3-2", 0.4),
        ];
        let check =
            |shares| certify_projected_protonation(&ions, &BTreeMap::from([("C".into(), shares)]));
        assert!(check(shares.clone()).is_ok());
        let mut permuted = shares.clone();
        permuted.reverse();
        assert!(check(permuted).is_ok());
        let mut missing_alias = shares.clone();
        missing_alias.remove(0);
        assert!(check(missing_alias).is_err());
        let mut replaced_alias = shares.clone();
        replaced_alias[1].0 = "HCO3-";
        assert!(check(replaced_alias).is_err());
        let mut wrong_duplicate = shares;
        wrong_duplicate[2].0 = "CO2(aq)";
        assert!(check(wrong_duplicate).is_err());
    }

    #[test]
    fn raw_finite_gas_readback_refuses_invalid_values_before_projection() {
        let vessel = Vessel::new(VesselId(0), "raw gas boundary");
        let mut problem = open_problem();
        problem.phases.clear();
        problem.external_gases.clear();
        problem.gases.push(("CO2(g)".into(), "CO2".into(), 0.0));
        for raw in [-1e-12, f64::NAN, f64::INFINITY] {
            let mut ions = readback(0.02);
            let result = PhreeqcEquilibrator::apply_balance_corrections(
                &vessel,
                &problem,
                &[], // Controlled numeric reader below; no native selected-output rows.
                &mut ions,
                &mut [],
                &[],
                &[],
                &|column| match column {
                    "g_CO2(g)" => Some(raw),
                    "pH" => Some(7.0),
                    "mu" => Some(0.1),
                    _ => None,
                },
                ComponentCertificate::Uncertified,
                false,
            );
            let error = result.expect_err("invalid raw gas must not be clamped");
            assert!(error.to_string().contains("invalid raw finite gas column"));
        }
    }

    #[test]
    fn finite_gas_redistribution_uses_owned_initial_and_final_amounts() {
        let mut vessel = Vessel::new(VesselId(0), "finite gas bookkeeping");
        vessel.deposit(SpeciesId::new("CO2"), Moles(0.01), Phase::Gas);
        let mut problem = open_problem();
        problem.phases.clear();
        problem.external_gases.clear();
        problem.gases.push(("CO2(g)".into(), "CO2".into(), 0.0));
        let mut ions = readback(0.024 + 1e-10);
        assert!(project(
            &vessel,
            &problem,
            &mut ions,
            &[],
            &[("CO2(g)".into(), "CO2".into(), 0.006)],
            false,
        )
        .unwrap());
        assert!((amount(&ions, "C") - 0.024).abs() < 1e-16);
    }

    #[test]
    fn tagged_state_stays_tagged_and_protonation_fractions_stay_native() {
        let mut vessel = Vessel::new(VesselId(0), "split bookkeeping");
        vessel.deposit(SpeciesId::new("water"), Moles(5.0), Phase::Liquid);
        let mut problem = open_problem();
        problem.totals = vec![("N(-3)".into(), 0.02), ("Cl".into(), 0.02)];
        problem.elements = vec!["N".into(), "Cl".into()];
        problem.phases.clear();
        problem.external_gases.clear();
        problem.gases.push(("NH3(g)".into(), "NH3".into(), 0.0));
        vessel.deposit(SpeciesId::new("NH3"), Moles(0.001), Phase::Gas);
        let mut ions = vec![("N(-3)".into(), 0.021 + 2e-10), ("Cl".into(), 0.02)];
        assert!(project(
            &vessel,
            &problem,
            &mut ions,
            &[],
            &[("NH3(g)".into(), "NH3".into(), 0.0)],
            false,
        )
        .unwrap());
        assert!((amount(&ions, "N(-3)") - 0.021).abs() < 1e-16);
        assert!(!ions.iter().any(|(key, _)| key == "N"));
        let fractions = BTreeMap::from([("N(-3)".into(), vec![("NH3", 0.25), ("NH4+", 0.75)])]);
        let (_, contents) = PhreeqcEquilibrator::rebuild_contents_and_events(
            &vessel,
            &problem,
            &[],
            0.1,
            &ions,
            &[],
            &[("NH3(g)".into(), "NH3".into(), 0.0)],
            &[],
            &fractions,
        );
        let nh3 = contents
            .iter()
            .find(|p| p.species.0 == "NH3" && p.phase == Phase::Aqueous)
            .unwrap()
            .moles
            .0;
        let nh4 = contents
            .iter()
            .find(|p| p.species.0 == "NH4+")
            .unwrap()
            .moles
            .0;
        assert!((nh3 / (nh3 + nh4) - 0.25).abs() < 1e-15);
    }

    #[test]
    fn oversized_invalid_and_unsupported_inputs_never_project() {
        let vessel = Vessel::new(VesselId(0), "negative controls");
        let mut problem = open_problem();
        for carbon in [0.016, f64::NAN, -0.01] {
            let mut ions = readback(carbon);
            assert!(project(
                &vessel,
                &problem,
                &mut ions,
                &[("CO2(g)".into(), 0.005)],
                &[],
                false,
            )
            .is_err());
        }
        let mut ions = readback(0.015);
        problem.external_gases[0].kind = ExternalGasKind::Dose;
        assert!(!project(
            &vessel,
            &problem,
            &mut ions,
            &[("CO2(g)".into(), 0.005)],
            &[],
            false,
        )
        .unwrap());
        problem.external_gases[0].kind = ExternalGasKind::Reservoir;
        problem.surfaces.push(SurfaceSites {
            label: "outside projection".into(),
            model: SurfaceModel::HydrousFerricOxide,
            mass: Grams(0.09),
            specific_area_m2_per_g: 600.0,
            strong_capacity: Moles(5e-6),
            weak_capacity: Moles(2e-4),
            occupancy: vec![],
            water_release: Moles(0.0),
        });
        assert!(!project(
            &vessel,
            &problem,
            &mut ions,
            &[("CO2(g)".into(), 0.005)],
            &[],
            false,
        )
        .unwrap());
        problem.surfaces.clear();
        problem.totals.push(("C(-4)".into(), 1e-4));
        assert!(!project(
            &vessel,
            &problem,
            &mut ions,
            &[("CO2(g)".into(), 0.005)],
            &[],
            false,
        )
        .unwrap());
    }
}

#[cfg(test)]
mod selected_value_failure_tests {
    use super::{missing, selected_value_failure, SelectedValueFailure};
    use kerotakis_core::phrase::{Phrase, Slot};
    use kerotakis_core::SolveError;

    fn reason_and_detail(rows: &[Vec<String>]) -> (Phrase, String, String) {
        match missing(rows, "mu") {
            SolveError::NotConverged {
                solver,
                detail,
                reason: Some(reason),
            } => (*reason, solver, detail),
            other => panic!("expected an owned readback reason, got {other:?}"),
        }
    }

    #[test]
    fn selected_value_failures_distinguish_absence_malformed_and_reader_policy() {
        let absent_header = Vec::<Vec<String>>::new();
        let missing_cell = vec![vec!["mu".to_string()], vec![]];
        let malformed = vec![vec!["mu".to_string()], vec!["not-a-number".to_string()]];
        let reader_unavailable = vec![vec!["mu".to_string()], vec!["0.25".to_string()]];

        assert!(matches!(
            selected_value_failure(&absent_header, "mu"),
            SelectedValueFailure::ColumnOrCellMissing
        ));
        assert!(matches!(
            selected_value_failure(&missing_cell, "mu"),
            SelectedValueFailure::ColumnOrCellMissing
        ));
        assert!(matches!(
            selected_value_failure(&malformed, "mu"),
            SelectedValueFailure::NumberMalformed
        ));
        assert!(matches!(
            selected_value_failure(&reader_unavailable, "mu"),
            SelectedValueFailure::ReaderUnavailable
        ));

        for (rows, expected_key) in [
            (
                absent_header.as_slice(),
                "solver-reason.aqueous.selected-column-or-cell-missing",
            ),
            (
                missing_cell.as_slice(),
                "solver-reason.aqueous.selected-column-or-cell-missing",
            ),
            (
                malformed.as_slice(),
                "solver-reason.aqueous.selected-number-malformed",
            ),
            (
                reader_unavailable.as_slice(),
                "solver-reason.aqueous.selected-reader-unavailable",
            ),
        ] {
            let (reason, solver, detail) = reason_and_detail(rows);
            assert_eq!(reason.key, expected_key);
            assert!(matches!(
                reason.slots.as_slice(),
                [(name, Slot::Text { text })] if name == "column" && text == "mu"
            ));
            assert_eq!(solver, "phreeqc-aqueous");
            assert_eq!(detail, "selected output lacks column 'mu'");
        }
    }
}
