//! Consolidated integration test binary.
//!
//! Cargo compiles every top-level `tests/*.rs` into its own statically linked
//! executable. Grouping tests here via `#[path = ...]` keeps every file at
//! its original path while linking one binary instead of dozens/hundreds.

#[path = "acid_from_sulfite.rs"]
mod acid_from_sulfite;
#[path = "acid_nitrates.rs"]
mod acid_nitrates;
#[path = "acid_on_pieces.rs"]
mod acid_on_pieces;
#[path = "acid_permanganate_endpoint.rs"]
mod acid_permanganate_endpoint;
#[path = "activity_range.rs"]
mod activity_range;
#[path = "agcl.rs"]
mod agcl;
#[path = "alkene_bromination.rs"]
mod alkene_bromination;
#[path = "ammonia_open_boundary.rs"]
mod ammonia_open_boundary;
#[path = "analytical_inventory.rs"]
mod analytical_inventory;
#[path = "anthocyanin_sulfite.rs"]
mod anthocyanin_sulfite;
#[path = "aqueous_continuation.rs"]
mod aqueous_continuation;
#[path = "aqueous_transfer_snapshot.rs"]
mod aqueous_transfer_snapshot;
#[path = "basic_copper_carbonate.rs"]
mod basic_copper_carbonate;
#[path = "basic_dialect_oracle.rs"]
mod basic_dialect_oracle;
#[path = "boiling_gases.rs"]
mod boiling_gases;
#[path = "boiling_plateau_lesson.rs"]
mod boiling_plateau_lesson;
#[path = "borate_speciation.rs"]
mod borate_speciation;
#[path = "bound_heat.rs"]
mod bound_heat;
#[path = "bridge_contract.rs"]
mod bridge_contract;
#[path = "brine_and_phosphate.rs"]
mod brine_and_phosphate;
#[path = "bulk_database_phases.rs"]
mod bulk_database_phases;
#[path = "bulk_solubility.rs"]
mod bulk_solubility;
#[path = "bundled_rates_oracle.rs"]
mod bundled_rates_oracle;
#[path = "calcium_phosphate.rs"]
mod calcium_phosphate;
#[path = "carbonate.rs"]
mod carbonate;
#[path = "census_locale.rs"]
mod census_locale;
#[path = "charged_component_inputs.rs"]
mod charged_component_inputs;
#[path = "chromatograph.rs"]
mod chromatograph;
#[path = "clock_co2_boundary.rs"]
mod clock_co2_boundary;
#[path = "cobalt_chloride_acid.rs"]
mod cobalt_chloride_acid;
#[path = "cold_brines.rs"]
mod cold_brines;
#[path = "colligative_numbers.rs"]
mod colligative_numbers;
#[path = "colour_endpoints.rs"]
mod colour_endpoints;
#[path = "complex_salts.rs"]
mod complex_salts;
#[path = "coupled_ammonia.rs"]
mod coupled_ammonia;
#[path = "crucible_decomposition.rs"]
mod crucible_decomposition;
#[path = "crystallisation_pricer.rs"]
mod crystallisation_pricer;
#[path = "crystallisation_validation.rs"]
mod crystallisation_validation;
#[path = "curated_reactants_survive_a_solve.rs"]
mod curated_reactants_survive_a_solve;
#[path = "diagnostic_freshness.rs"]
mod diagnostic_freshness;
#[path = "dialect_corpus.rs"]
mod dialect_corpus;
#[path = "differential_oracle.rs"]
mod differential_oracle;
#[path = "displacement.rs"]
mod displacement;
#[path = "displacement_exhausted.rs"]
mod displacement_exhausted;
#[path = "displacement_rate.rs"]
mod displacement_rate;
#[path = "dissolving_has_an_end.rs"]
mod dissolving_has_an_end;
#[path = "drain.rs"]
mod drain;
#[path = "dry_melting.rs"]
mod dry_melting;
#[path = "electrolyse_solution.rs"]
mod electrolyse_solution;
#[path = "engine_call_budget.rs"]
mod engine_call_budget;
#[path = "enthalpy_basis.rs"]
mod enthalpy_basis;
#[path = "equilibrator.rs"]
mod equilibrator;
#[path = "error_location_parity.rs"]
mod error_location_parity;
#[path = "ex21_observable_parity.rs"]
mod ex21_observable_parity;
#[path = "exchange.rs"]
mod exchange;
#[path = "exchange_transport.rs"]
mod exchange_transport;
#[path = "family_aqueous_tail.rs"]
mod family_aqueous_tail;
#[path = "faraday.rs"]
mod faraday;
#[path = "finite_gas_moles.rs"]
mod finite_gas_moles;
#[path = "finite_gas_temperature.rs"]
mod finite_gas_temperature;
#[path = "food_chemistry.rs"]
mod food_chemistry;
#[path = "formula_parser_diff.rs"]
mod formula_parser_diff;
#[path = "freezing_round_trip.rs"]
mod freezing_round_trip;
#[path = "hard_water.rs"]
mod hard_water;
#[path = "headspace.rs"]
mod headspace;
#[path = "heating_never_cools.rs"]
mod heating_never_cools;
#[path = "hot_waits.rs"]
mod hot_waits;
#[path = "hydrate_conservation.rs"]
mod hydrate_conservation;
#[path = "hydrogen_sulfide_uptake.rs"]
mod hydrogen_sulfide_uptake;
#[path = "hydroxide_redissolution.rs"]
mod hydroxide_redissolution;
#[path = "hypochlorite_speciation.rs"]
mod hypochlorite_speciation;
#[path = "ignite_over_fizz.rs"]
mod ignite_over_fizz;
#[path = "indicator_endpoints.rs"]
mod indicator_endpoints;
#[path = "iodide_thiosulfate.rs"]
mod iodide_thiosulfate;
#[path = "iron_on_metal.rs"]
mod iron_on_metal;
#[path = "iron_oxygenation.rs"]
mod iron_oxygenation;
#[path = "kinetic_reactants_survive_a_solve.rs"]
mod kinetic_reactants_survive_a_solve;
#[path = "kinetics_trajectory.rs"]
mod kinetics_trajectory;
#[path = "kinetics_trajectory_oracle.rs"]
mod kinetics_trajectory_oracle;
#[path = "kno3_cooling.rs"]
mod kno3_cooling;
#[path = "lactate_speciation.rs"]
mod lactate_speciation;
#[path = "lesson_thermal_contract.rs"]
mod lesson_thermal_contract;
#[path = "ligand_reference.rs"]
mod ligand_reference;
#[path = "liquid_colour.rs"]
mod liquid_colour;
#[path = "measured_acidity.rs"]
mod measured_acidity;
#[path = "metal_reactivity.rs"]
mod metal_reactivity;
#[path = "metals_in_brine.rs"]
mod metals_in_brine;
#[path = "metastable.rs"]
mod metastable;
#[path = "milk_buffer.rs"]
mod milk_buffer;
#[path = "mineral_crosswalk.rs"]
mod mineral_crosswalk;
#[path = "mineral_lumps.rs"]
mod mineral_lumps;
#[path = "missing_species.rs"]
mod missing_species;
#[path = "mix.rs"]
mod mix;
#[path = "mix_finite_inventory.rs"]
mod mix_finite_inventory;
#[path = "mix_redox_boundary.rs"]
mod mix_redox_boundary;
mod mixed_melts;
#[path = "molecular_acids.rs"]
mod molecular_acids;
#[path = "molecular_dissolution_heat.rs"]
mod molecular_dissolution_heat;
#[path = "my_basic_preview.rs"]
mod my_basic_preview;
#[path = "named_hydrolysis.rs"]
mod named_hydrolysis;
#[path = "native_aqueous_overlap.rs"]
mod native_aqueous_overlap;
#[path = "native_bio_curiosity_clock.rs"]
mod native_bio_curiosity_clock;
#[path = "native_cabbage_thermal_dom.rs"]
mod native_cabbage_thermal_dom;
#[path = "native_chalk_mineral_heat.rs"]
mod native_chalk_mineral_heat;
#[path = "native_delta_h.rs"]
mod native_delta_h;
#[path = "native_reservoir_endpoint.rs"]
mod native_reservoir_endpoint;
#[path = "ni_al_hydroxide.rs"]
mod ni_al_hydroxide;
#[path = "nitrates_to_oxides.rs"]
mod nitrates_to_oxides;
#[path = "nitrous_acid_buffer.rs"]
mod nitrous_acid_buffer;
#[path = "no_basic.rs"]
mod no_basic;
#[path = "opaque_clock_boundary.rs"]
mod opaque_clock_boundary;
#[path = "open_gas_boundary.rs"]
mod open_gas_boundary;
#[path = "open_gas_oxide_species.rs"]
mod open_gas_oxide_species;
#[path = "order_invariance.rs"]
mod order_invariance;
#[path = "organic_solids.rs"]
mod organic_solids;
mod own_water;
#[path = "oxalate.rs"]
mod oxalate;
#[path = "oxide_heat.rs"]
mod oxide_heat;
#[path = "partial_freezing.rs"]
mod partial_freezing;
#[path = "particle_census.rs"]
mod particle_census;
#[path = "pe_authority.rs"]
mod pe_authority;
#[path = "peroxide_medium.rs"]
mod peroxide_medium;
#[path = "phenols_and_aniline.rs"]
mod phenols_and_aniline;
#[path = "physical_solid_settling.rs"]
mod physical_solid_settling;
#[path = "positive_phase_inventory.rs"]
mod positive_phase_inventory;
#[path = "pourbaix.rs"]
mod pourbaix;
#[path = "provenance.rs"]
mod provenance;
#[path = "qualitative.rs"]
mod qualitative;
#[path = "r1_acceptance.rs"]
mod r1_acceptance;
#[path = "reaction_heat.rs"]
mod reaction_heat;
#[path = "reactive_gas.rs"]
mod reactive_gas;
#[path = "redox.rs"]
mod redox;
#[path = "redox_beside_a_fizz.rs"]
mod redox_beside_a_fizz;
#[path = "redox_heat.rs"]
mod redox_heat;
#[path = "redox_respeciation.rs"]
mod redox_respeciation;
#[path = "redox_species_engine.rs"]
mod redox_species_engine;
#[path = "redox_titrimetry.rs"]
mod redox_titrimetry;
#[path = "registry_solids.rs"]
mod registry_solids;
#[path = "resource_limits.rs"]
mod resource_limits;
#[path = "role_charge_balance.rs"]
mod role_charge_balance;
#[path = "saturation_versus_equilibrium_phase.rs"]
mod saturation_versus_equilibrium_phase;
#[path = "school_salts.rs"]
mod school_salts;
#[path = "sealed_mass.rs"]
mod sealed_mass;
#[path = "secondary_selector_replay.rs"]
mod secondary_selector_replay;
#[path = "separations.rs"]
mod separations;
#[path = "silicate.rs"]
mod silicate;
#[path = "silver_ammine_route.rs"]
mod silver_ammine_route;
#[path = "solid_registry_matching.rs"]
mod solid_registry_matching;
#[path = "solid_solution.rs"]
mod solid_solution;
#[path = "solids_in_acid.rs"]
mod solids_in_acid;
#[path = "soluble_salt_class.rs"]
mod soluble_salt_class;
#[path = "solver_closure.rs"]
mod solver_closure;
#[path = "speciation.rs"]
mod speciation;
#[path = "standalone_basic_corpus.rs"]
mod standalone_basic_corpus;
#[path = "strong_solutions.rs"]
mod strong_solutions;
#[path = "suggestions.rs"]
mod suggestions;
#[path = "sulfide_family.rs"]
mod sulfide_family;
#[path = "sulfite_speciation.rs"]
mod sulfite_speciation;
#[path = "sulfur_dioxide_gas.rs"]
mod sulfur_dioxide_gas;
#[path = "surface_transport.rs"]
mod surface_transport;
#[path = "sweep_d_species.rs"]
mod sweep_d_species;
#[path = "thermal_chemistry.rs"]
mod thermal_chemistry;
#[path = "thiosulfate_speciation.rs"]
mod thiosulfate_speciation;
#[path = "titration_refinement.rs"]
mod titration_refinement;
#[path = "transport_effluent_ownership.rs"]
mod transport_effluent_ownership;
#[path = "transport_feed_triggers.rs"]
mod transport_feed_triggers;
#[path = "two_liquids.rs"]
mod two_liquids;
#[path = "unknown_water.rs"]
mod unknown_water;
#[path = "unsupported_ionic.rs"]
mod unsupported_ionic;
#[path = "validity_ceiling.rs"]
mod validity_ceiling;
#[path = "warder_titration.rs"]
mod warder_titration;
#[path = "weak_acid.rs"]
mod weak_acid;

#[test]
fn all_integration_test_files_are_wired() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let wired: std::collections::BTreeSet<&str> = [
        "acid_base",
        "acid_from_sulfite",
        "acid_nitrates",
        "acid_on_pieces",
        "acid_permanganate_cache_only",
        "acid_permanganate_endpoint",
        "activity_range",
        "agcl",
        "alkene_bromination",
        "ammonia_open_boundary",
        "analytical_inventory",
        "anthocyanin_sulfite",
        "aqueous_continuation",
        "aqueous_continuation_cache_only",
        "aqueous_transfer_snapshot",
        "basic_copper_carbonate",
        "basic_dialect_oracle",
        "boiling_gases",
        "boiling_plateau_lesson",
        "borate_speciation",
        "bound_heat",
        "bridge_contract",
        "brine_and_phosphate",
        "bulk_database_phases",
        "bulk_solubility",
        "bundled_rates_oracle",
        "calcium_phosphate",
        "carbonate",
        "census_locale",
        "charged_component_inputs",
        "chromatograph",
        "clock_co2_boundary",
        "cobalt_chloride_acid",
        "colligative_numbers",
        "colour_endpoints",
        "complex_salts",
        "coupled_ammonia",
        "crucible_decomposition",
        "crystallisation_pricer",
        "crystallisation_route_coverage",
        "crystallisation_validation",
        "curated_reachability_at_runtime",
        "curated_reactants_survive_a_solve",
        "diagnostic_freshness",
        "dialect_corpus",
        "differential_oracle",
        "displacement",
        "displacement_exhausted",
        "displacement_rate",
        "dissolution_enthalpy_coverage",
        "dissolving_has_an_end",
        "drain",
        "dry_melting",
        "electrolyse_solution",
        "engine_call_budget",
        "enthalpy_basis",
        "equilibrator",
        "error_location_parity",
        "ex21_observable_parity",
        "exchange",
        "exchange_transport",
        "family_aqueous_tail",
        "faraday",
        "finite_gas_moles",
        "finite_gas_temperature",
        "food_chemistry",
        "formula_parser_diff",
        "gas_phase_coverage",
        "hard_water",
        "headspace",
        "heating_never_cools",
        "hot_waits",
        "hydrate_conservation",
        "hydrogen_sulfide_uptake",
        "hydroxide_redissolution",
        "hypochlorite_speciation",
        "ignite_over_fizz",
        "indicator_endpoints",
        "instrument_oracle",
        "iodide_thiosulfate",
        "iron_on_metal",
        "iron_oxygenation",
        "kinetic_reactants_survive_a_solve",
        "kinetics_trajectory",
        "kinetics_trajectory_oracle",
        "cold_brines",
        "freezing_round_trip",
        "kno3_cooling",
        "lactate_speciation",
        "lesson_thermal_contract",
        "ligand_reference",
        "liquid_colour",
        "measured_acidity",
        "metal_ligand_routing",
        "metal_reactivity",
        "metals_in_brine",
        "metastable",
        "milk_buffer",
        "mineral_crosswalk",
        "mineral_lumps",
        "missing_species",
        "mix",
        "mix_finite_inventory",
        "mix_redox_boundary",
        "mixed_melts",
        "molecular_acids",
        "molecular_dissolution_heat",
        "my_basic_preview",
        "named_hydrolysis",
        "native_aqueous_overlap",
        "native_bio_curiosity_clock",
        "native_cabbage_thermal_dom",
        "native_chalk_mineral_heat",
        "native_delta_h",
        "native_reservoir_endpoint",
        "ni_al_hydroxide",
        "nitrates_to_oxides",
        "nitrous_acid_buffer",
        "no_basic",
        "official_examples_completion",
        "opaque_clock_boundary",
        "open_gas_boundary",
        "open_gas_oxide_species",
        "order_invariance",
        "organic_solids",
        "own_water",
        "oxalate",
        "oxide_heat",
        "partial_freezing",
        "particle_census",
        "pe_authority",
        "peroxide_medium",
        "phenols_and_aniline",
        "physical_solid_settling",
        "positive_phase_inventory",
        "pourbaix",
        "prewarm",
        "provenance",
        "qualitative",
        "r1_acceptance",
        "reaction_heat",
        "reactive_gas",
        "redox",
        "redox_beside_a_fizz",
        "redox_heat",
        "redox_isolation_probe",
        "redox_respeciation",
        "redox_species_engine",
        "redox_titrimetry",
        "registry_solids",
        "resource_limits",
        "role_charge_balance",
        "saturation_versus_equilibrium_phase",
        "school_salts",
        "sealed_mass",
        "secondary_selector_replay",
        "separations",
        "silicate",
        "silver_ammine_route",
        "solid_registry_matching",
        "solid_solution",
        "solids_in_acid",
        "soluble_salt_class",
        "solver_closure",
        "speciation",
        "standalone_basic_corpus",
        "strong_solutions",
        "suggestions",
        "suite",
        "sulfide_family",
        "sulfite_speciation",
        "sulfur_dioxide_gas",
        "surface",
        "surface_transport",
        "sweep_d_species",
        "thermal_chemistry",
        "thiosulfate_speciation",
        "titration_refinement",
        "transport_effluent_ownership",
        "transport_feed_triggers",
        "two_liquids",
        "unknown_water",
        "unsupported_ionic",
        "validity_ceiling",
        "warder_titration",
        "weak_acid",
    ]
    .into_iter()
    .collect();
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("read tests/") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap();
            if !wired.contains(stem) {
                missing.push(stem.to_string());
            }
        }
    }
    assert!(
        missing.is_empty(),
        "unwired integration test files in {}: {missing:?} — add them to tests/suite.rs or Cargo.toml [[test]]",
        dir.display()
    );
}
