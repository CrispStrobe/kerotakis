//! Consolidated integration test binary.
//!
//! Cargo compiles every top-level `tests/*.rs` into its own statically linked
//! executable. Grouping tests here via `#[path = ...]` keeps every file at
//! its original path while linking one binary instead of dozens/hundreds.

#[path = "accuracy_corpus.rs"]
mod accuracy_corpus;
#[path = "acid_metal_cell.rs"]
mod acid_metal_cell;
#[path = "acid_permanganate_endpoint.rs"]
mod acid_permanganate_endpoint;
#[path = "adsorption.rs"]
mod adsorption;
#[path = "adsorption_delta.rs"]
mod adsorption_delta;
#[path = "ambient_heat.rs"]
mod ambient_heat;
#[path = "amount_foundation.rs"]
mod amount_foundation;
#[path = "amylase.rs"]
mod amylase;
#[path = "apparatus_geometry.rs"]
mod apparatus_geometry;
#[path = "aqueous_continuation.rs"]
mod aqueous_continuation;
#[path = "aqueous_overlap_ownership.rs"]
mod aqueous_overlap_ownership;
#[path = "aqueous_transfer_snapshot.rs"]
mod aqueous_transfer_snapshot;
#[path = "atomic_distil_refusal.rs"]
mod atomic_distil_refusal;
#[path = "basic_copper_carbonate_input.rs"]
mod basic_copper_carbonate_input;
#[path = "batteries.rs"]
mod batteries;
#[path = "boil_dry_ceiling.rs"]
mod boil_dry_ceiling;
#[path = "borrowed_solver_routes.rs"]
mod borrowed_solver_routes;
#[path = "brine_phase_energy.rs"]
mod brine_phase_energy;
#[path = "c1_phase_change.rs"]
mod c1_phase_change;
#[path = "centrifuging.rs"]
mod centrifuging;
#[path = "chlorine.rs"]
mod chlorine;
#[path = "chromatograph.rs"]
mod chromatograph;
#[path = "chromophore_coverage.rs"]
mod chromophore_coverage;
#[path = "column_breakthrough.rs"]
mod column_breakthrough;
#[path = "combustion.rs"]
mod combustion;
#[path = "compensated_stock_contracts.rs"]
mod compensated_stock_contracts;
#[path = "compensated_stock_precision_boundaries.rs"]
mod compensated_stock_precision_boundaries;
#[path = "composed_locale.rs"]
mod composed_locale;
#[path = "conservation.rs"]
mod conservation;
#[path = "corpus_a_observables.rs"]
mod corpus_a_observables;
#[path = "corpus_b_t5.rs"]
mod corpus_b_t5;
#[path = "corpus_b_t6.rs"]
mod corpus_b_t6;
#[path = "corpus_b_t7.rs"]
mod corpus_b_t7;
#[path = "corrosion.rs"]
mod corrosion;
#[path = "coupled_phase_solve.rs"]
mod coupled_phase_solve;
#[path = "dataset_model_locale.rs"]
mod dataset_model_locale;
#[path = "delta_inventory_contracts.rs"]
mod delta_inventory_contracts;
#[path = "delta_thermal_contracts.rs"]
mod delta_thermal_contracts;
#[path = "did_not_ignite.rs"]
mod did_not_ignite;
#[path = "dilute.rs"]
mod dilute;
#[path = "direct_model_routes.rs"]
mod direct_model_routes;
#[path = "discard_verb.rs"]
mod discard_verb;
#[path = "distil.rs"]
mod distil;
#[path = "electrochem.rs"]
mod electrochem;
#[path = "element_coverage.rs"]
mod element_coverage;
#[path = "energy_transfer.rs"]
mod energy_transfer;
#[path = "enzyme_activity.rs"]
mod enzyme_activity;
#[path = "enzyme_families.rs"]
mod enzyme_families;
#[path = "exchange.rs"]
mod exchange;
#[path = "family_gate_legacy.rs"]
mod family_gate_legacy;
#[path = "family_gate_locale.rs"]
mod family_gate_locale;
#[path = "family_gate_registry_locale.rs"]
mod family_gate_registry_locale;
#[path = "fermentation.rs"]
mod fermentation;
#[path = "finite_script_quantities.rs"]
mod finite_script_quantities;
#[path = "fluid_pack_identity.rs"]
mod fluid_pack_identity;
#[path = "foam_observable.rs"]
mod foam_observable;
#[path = "food_colour.rs"]
mod food_colour;
#[path = "frozen_behavior.rs"]
mod frozen_behavior;
#[path = "gap_beside_a_colour_change.rs"]
mod gap_beside_a_colour_change;
#[path = "gas_mechanism_clock.rs"]
mod gas_mechanism_clock;
#[path = "gas_mechanism_packs.rs"]
mod gas_mechanism_packs;
#[path = "gas_tests.rs"]
mod gas_tests;
#[path = "generic_cp_and_litmus.rs"]
mod generic_cp_and_litmus;
#[path = "grinding.rs"]
mod grinding;
#[path = "hair_bleach.rs"]
mod hair_bleach;
#[path = "halogen_redox.rs"]
mod halogen_redox;
#[path = "hazard_locale.rs"]
mod hazard_locale;
#[path = "headspace.rs"]
mod headspace;
#[path = "heat_capacity_ledger.rs"]
mod heat_capacity_ledger;
#[path = "heat_of_mixing.rs"]
mod heat_of_mixing;
#[path = "henry_oracle.rs"]
mod henry_oracle;
#[path = "honesty.rs"]
mod honesty;
#[path = "household_fizz.rs"]
mod household_fizz;
#[path = "hydrate_dehydration_refusal.rs"]
mod hydrate_dehydration_refusal;
#[path = "i18n_coverage.rs"]
mod i18n_coverage;
#[path = "ideal_still_portion_validation.rs"]
mod ideal_still_portion_validation;
#[path = "ideal_still_refusal_diagnostics.rs"]
mod ideal_still_refusal_diagnostics;
#[path = "indicator_optical_coverage.rs"]
mod indicator_optical_coverage;
#[path = "inert_and_dissolved.rs"]
mod inert_and_dissolved;
#[path = "inference_validation.rs"]
mod inference_validation;
#[path = "iodide_peroxide_two_term.rs"]
mod iodide_peroxide_two_term;
#[path = "iodide_redox_route.rs"]
mod iodide_redox_route;
#[path = "iodine_chemistry.rs"]
mod iodine_chemistry;
#[path = "iodine_clock.rs"]
mod iodine_clock;
#[path = "iodine_free_partition.rs"]
mod iodine_free_partition;
#[path = "iodine_inventory.rs"]
mod iodine_inventory;
#[path = "ionic_render.rs"]
mod ionic_render;
#[path = "irradiation.rs"]
mod irradiation;
#[path = "kids_luminol_temperature.rs"]
mod kids_luminol_temperature;
#[path = "kids_water_filter.rs"]
mod kids_water_filter;
#[path = "kitchen_biology.rs"]
mod kitchen_biology;
#[path = "lab_reagent_bottles.rs"]
mod lab_reagent_bottles;
#[path = "layer_admission.rs"]
mod layer_admission;
#[path = "layer_sharing.rs"]
mod layer_sharing;
#[path = "layers.rs"]
mod layers;
#[path = "lemon_paper_mark.rs"]
mod lemon_paper_mark;
#[path = "liquid_contact.rs"]
mod liquid_contact;
#[path = "liquid_extraction.rs"]
mod liquid_extraction;
#[path = "liquid_partition_refusals.rs"]
mod liquid_partition_refusals;
#[path = "list_grammar.rs"]
mod list_grammar;
#[path = "magic_milk.rs"]
mod magic_milk;
#[path = "magnetic_materials.rs"]
mod magnetic_materials;
#[path = "material_object_state.rs"]
mod material_object_state;
#[path = "measurement.rs"]
mod measurement;
#[path = "measurement_validation.rs"]
mod measurement_validation;
#[path = "mechanism_cantera_audit.rs"]
mod mechanism_cantera_audit;
#[path = "melting_point.rs"]
mod melting_point;
#[path = "melting_range_latent_heat.rs"]
mod melting_range_latent_heat;
#[path = "milk_colloid.rs"]
mod milk_colloid;
#[path = "milk_curdling.rs"]
mod milk_curdling;
#[path = "mix.rs"]
mod mix;
#[path = "named_alkaline.rs"]
mod named_alkaline;
#[path = "nested_rate_admission_contracts.rs"]
mod nested_rate_admission_contracts;
#[path = "neutral_blank_note_locale.rs"]
mod neutral_blank_note_locale;
#[path = "nitrate_decomposition.rs"]
mod nitrate_decomposition;
#[path = "nitrogen_oxides.rs"]
mod nitrogen_oxides;
#[path = "nonaqueous.rs"]
mod nonaqueous;
#[path = "nonaqueous_routing.rs"]
mod nonaqueous_routing;
#[path = "nonaqueous_solution.rs"]
mod nonaqueous_solution;
#[path = "nuclear.rs"]
mod nuclear;
#[path = "nuclide_inventory_serde_contracts.rs"]
mod nuclide_inventory_serde_contracts;
#[path = "nuclide_state_validation_contracts.rs"]
mod nuclide_state_validation_contracts;
#[path = "oil_emulsion.rs"]
mod oil_emulsion;
#[path = "optical_sample_admission.rs"]
mod optical_sample_admission;
#[path = "optical_species_labels.rs"]
mod optical_species_labels;
#[path = "ordinary_delta_state_contracts.rs"]
mod ordinary_delta_state_contracts;
#[path = "org_react.rs"]
mod org_react;
#[path = "organic_equilibrium_grid.rs"]
mod organic_equilibrium_grid;
#[path = "organic_partition.rs"]
mod organic_partition;
#[path = "organic_qualitative_tests.rs"]
mod organic_qualitative_tests;
#[path = "owned_solver_reason.rs"]
mod owned_solver_reason;
#[path = "paint_colour.rs"]
mod paint_colour;
#[path = "paraffin_melt_density.rs"]
mod paraffin_melt_density;
#[path = "parse_roundtrip.rs"]
mod parse_roundtrip;
#[path = "particles_operator.rs"]
mod particles_operator;
#[path = "partition_consumer_admission.rs"]
mod partition_consumer_admission;
#[path = "permanganate.rs"]
mod permanganate;
#[path = "peroxide_heat_basis.rs"]
mod peroxide_heat_basis;
#[path = "peroxide_iodide_acid_partition.rs"]
mod peroxide_iodide_acid_partition;
#[path = "phase_cap_energy.rs"]
mod phase_cap_energy;
#[path = "phase_cooling_energy.rs"]
mod phase_cooling_energy;
#[path = "phase_heat_capacity.rs"]
mod phase_heat_capacity;
#[path = "phase_owned_transfers.rs"]
mod phase_owned_transfers;
#[path = "phase_routes.rs"]
mod phase_routes;
#[path = "phase_transfer_resolution.rs"]
mod phase_transfer_resolution;
#[path = "phase_typed_withdraw.rs"]
mod phase_typed_withdraw;
#[path = "phase_without_aqueous.rs"]
mod phase_without_aqueous;
#[path = "physical_solid_settling.rs"]
mod physical_solid_settling;
#[path = "plain_words.rs"]
mod plain_words;
#[path = "potential_redox.rs"]
mod potential_redox;
#[path = "precision_tiers.rs"]
mod precision_tiers;
#[path = "prepared_kitchen_objects.rs"]
mod prepared_kitchen_objects;
#[path = "prepared_material_identity.rs"]
mod prepared_material_identity;
#[path = "pressure_boiling.rs"]
mod pressure_boiling;
#[path = "proportional_transfer.rs"]
mod proportional_transfer;
#[path = "protein_denaturation.rs"]
mod protein_denaturation;
#[path = "react_diagnostics.rs"]
mod react_diagnostics;
#[path = "redox_species.rs"]
mod redox_species;
#[path = "redox_titrimetry.rs"]
mod redox_titrimetry;
#[path = "refusal_locale.rs"]
mod refusal_locale;
#[path = "refusal_missing_vessel.rs"]
mod refusal_missing_vessel;
#[path = "refusal_preflight_atomicity.rs"]
mod refusal_preflight_atomicity;
#[path = "registry_applicability_runtime_route_contracts.rs"]
mod registry_applicability_runtime_route_contracts;
#[path = "registry_consistent_phase_selection_contracts.rs"]
mod registry_consistent_phase_selection_contracts;
#[path = "registry_loader_applicability_contracts.rs"]
mod registry_loader_applicability_contracts;
#[path = "registry_loader_phase_selection_contracts.rs"]
mod registry_loader_phase_selection_contracts;
#[path = "registry_loader_property_contracts.rs"]
mod registry_loader_property_contracts;
#[path = "registry_loader_unit_contracts.rs"]
mod registry_loader_unit_contracts;
#[path = "registry_neutral_zero_cp_contracts.rs"]
mod registry_neutral_zero_cp_contracts;
#[path = "registry_scaled_pack_metadata_contracts.rs"]
mod registry_scaled_pack_metadata_contracts;
#[path = "registry_unit_alias_equivalence_contracts.rs"]
mod registry_unit_alias_equivalence_contracts;
#[path = "remove_vessel.rs"]
mod remove_vessel;
#[path = "render_locale.rs"]
mod render_locale;
#[path = "repeated_honesty.rs"]
mod repeated_honesty;
#[path = "required_solid_solution_contracts.rs"]
mod required_solid_solution_contracts;
#[path = "required_solver_conservation_contracts.rs"]
mod required_solver_conservation_contracts;
#[path = "required_solver_ledger_boundaries.rs"]
mod required_solver_ledger_boundaries;
#[path = "required_solver_ledger_supplement.rs"]
mod required_solver_ledger_supplement;
#[path = "required_solver_policy_controls.rs"]
mod required_solver_policy_controls;
#[path = "residue_heat_capacity.rs"]
mod residue_heat_capacity;
#[path = "reviewed_transition_points.rs"]
mod reviewed_transition_points;
#[path = "routing_locale.rs"]
mod routing_locale;
#[path = "safety_veto_atomicity.rs"]
mod safety_veto_atomicity;
#[path = "scene_authority.rs"]
mod scene_authority;
#[path = "scene_bulk_objects.rs"]
mod scene_bulk_objects;
#[path = "scene_numbers.rs"]
mod scene_numbers;
#[path = "selectivity.rs"]
mod selectivity;
#[path = "senses.rs"]
mod senses;
#[path = "separation_receivers.rs"]
mod separation_receivers;
#[path = "signed_cell_leads.rs"]
mod signed_cell_leads;
#[path = "silver_metathesis.rs"]
mod silver_metathesis;
#[path = "solid_reagent_dissolution.rs"]
mod solid_reagent_dissolution;
#[path = "solid_solution.rs"]
mod solid_solution;
#[path = "solid_solution_aggregate_validity.rs"]
mod solid_solution_aggregate_validity;
#[path = "solid_solution_state_contracts.rs"]
mod solid_solution_state_contracts;
#[path = "solvent_electrolysis_balance.rs"]
mod solvent_electrolysis_balance;
#[path = "solver_boundary_contracts.rs"]
mod solver_boundary_contracts;
#[path = "solver_electrode_schema_contracts.rs"]
mod solver_electrode_schema_contracts;
#[path = "solver_snapshot_contracts.rs"]
mod solver_snapshot_contracts;
#[path = "solver_snapshot_edit_contracts.rs"]
mod solver_snapshot_edit_contracts;
#[path = "solver_stack_atomic_contracts.rs"]
mod solver_stack_atomic_contracts;
#[path = "solver_transactions.rs"]
mod solver_transactions;
#[path = "spark_flame.rs"]
mod spark_flame;
#[path = "spill_breakage.rs"]
mod spill_breakage;
#[path = "spill_persistence.rs"]
mod spill_persistence;
#[path = "states.rs"]
mod states;
#[path = "still_refusal_diagnostics.rs"]
mod still_refusal_diagnostics;
#[path = "stirring.rs"]
mod stirring;
#[path = "stock.rs"]
mod stock;
#[path = "stock_precision_contracts.rs"]
mod stock_precision_contracts;
#[path = "stock_refusal_short_circuit.rs"]
mod stock_refusal_short_circuit;
#[path = "stock_solutions.rs"]
mod stock_solutions;
#[path = "stocking_phase.rs"]
mod stocking_phase;
#[path = "strong_reserve_coverage.rs"]
mod strong_reserve_coverage;
#[path = "sucrose_dissolution.rs"]
mod sucrose_dissolution;
#[path = "sulfur_iv_coupling.rs"]
mod sulfur_iv_coupling;
#[path = "sunscreen.rs"]
mod sunscreen;
#[path = "surface_spread.rs"]
mod surface_spread;
#[path = "terminal_command_grammar.rs"]
mod terminal_command_grammar;
#[path = "thermal_chemistry.rs"]
mod thermal_chemistry;
#[path = "thermal_decomp.rs"]
mod thermal_decomp;
#[path = "thermometer_latent_qualifier.rs"]
mod thermometer_latent_qualifier;
#[path = "titration_trial_admission_contracts.rs"]
mod titration_trial_admission_contracts;
#[path = "titration_trial_publication_contracts.rs"]
mod titration_trial_publication_contracts;
#[path = "transition_points_any_phase.rs"]
mod transition_points_any_phase;
#[path = "transitions_beyond_water.rs"]
mod transitions_beyond_water;
#[path = "transport.rs"]
mod transport;
#[path = "transport_effluent_ownership.rs"]
mod transport_effluent_ownership;
#[path = "transport_feed_ledger.rs"]
mod transport_feed_ledger;
#[path = "transport_reservoir_source_term.rs"]
mod transport_reservoir_source_term;
#[path = "transport_source_withdrawal.rs"]
mod transport_source_withdrawal;
#[path = "transport_surface_reequilibration.rs"]
mod transport_surface_reequilibration;
#[path = "transport_verb.rs"]
mod transport_verb;
#[path = "unresolved_material_mass.rs"]
mod unresolved_material_mass;
#[path = "uvvis_absorptivity.rs"]
mod uvvis_absorptivity;
#[path = "vegetable_oil_layers.rs"]
mod vegetable_oil_layers;
#[path = "vitamin_c.rs"]
mod vitamin_c;
#[path = "water_fusion_authority.rs"]
mod water_fusion_authority;
#[path = "water_input_alias.rs"]
mod water_input_alias;
#[path = "watercolour_revision.rs"]
mod watercolour_revision;
#[path = "withdrawal_trace.rs"]
mod withdrawal_trace;
#[path = "yaml_mechanism_parser_contracts.rs"]
mod yaml_mechanism_parser_contracts;

#[test]
fn all_integration_test_files_are_wired() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let wired: std::collections::BTreeSet<&str> = [
        "accuracy_corpus",
        "acid_metal_cell",
        "acid_permanganate_endpoint",
        "adsorption",
        "adsorption_delta",
        "allocation_profile",
        "ambient_heat",
        "amount_foundation",
        "amylase",
        "apparatus_geometry",
        "aqueous_continuation",
        "aqueous_overlap_ownership",
        "aqueous_transfer_snapshot",
        "atomic_distil_refusal",
        "basic_copper_carbonate_input",
        "batteries",
        "boil_dry_ceiling",
        "borrowed_solver_routes",
        "brine_phase_energy",
        "buoyancy",
        "c1_phase_change",
        "centrifuging",
        "chlorine",
        "chromatograph",
        "chromophore_coverage",
        "column_breakthrough",
        "combustion",
        "compensated_amount_contracts",
        "compensated_stock_contracts",
        "compensated_stock_precision_boundaries",
        "composed_locale",
        "conductivity_sources",
        "conservation",
        "corpus_a_observables",
        "corpus_b_t5",
        "corpus_b_t6",
        "corpus_b_t7",
        "corrosion",
        "coupled_phase_solve",
        "crystallisation_heat",
        "crystallisation_unpriced",
        "dataset_model_locale",
        "delta_inventory_contracts",
        "delta_thermal_contracts",
        "density",
        "did_not_ignite",
        "dilute",
        "direct_model_routes",
        "discard_verb",
        "distil",
        "electrochem",
        "element_coverage",
        "energy_transfer",
        "english_input_alias",
        "enzyme_activity",
        "enzyme_families",
        "exchange",
        "family_gate_legacy",
        "family_gate_locale",
        "family_gate_registry_locale",
        "fermentation",
        "finite_script_quantities",
        "float_or_sink",
        "fluid_pack_identity",
        "foam_observable",
        "food_colour",
        "frozen_behavior",
        "gap_beside_a_colour_change",
        "gas_mechanism_clock",
        "gas_mechanism_packs",
        "gas_tests",
        "generic_cp_and_litmus",
        "grinding",
        "hair_bleach",
        "halogen_redox",
        "hazard_locale",
        "headspace",
        "heat_capacity_curves",
        "heat_capacity_ledger",
        "heat_of_mixing",
        "henry_oracle",
        "honesty",
        "household_fizz",
        "hydrate_dehydration_refusal",
        "i18n_coverage",
        "ideal_still_portion_validation",
        "ideal_still_refusal_diagnostics",
        "indicator_optical_coverage",
        "inert_and_dissolved",
        "inference_validation",
        "input_alias_coverage",
        "instrument_oracle",
        "iodide_peroxide_two_term",
        "iodide_redox_route",
        "iodine_chemistry",
        "iodine_clock",
        "iodine_free_partition",
        "iodine_inventory",
        "ionic_render",
        "irradiation",
        "kids_luminol_temperature",
        "kids_water_filter",
        "kitchen_biology",
        "lab_reagent_bottles",
        "layer_admission",
        "layer_sharing",
        "layers",
        "lemon_paper_mark",
        "liquid_contact",
        "liquid_extraction",
        "liquid_partition_refusals",
        "list_grammar",
        "loader_fidelity",
        "magic_milk",
        "magnetic_materials",
        "material_object_state",
        "material_recipe",
        "measurement",
        "measurement_validation",
        "mechanism_cantera_audit",
        "melting_point",
        "melting_range_latent_heat",
        "milk_colloid",
        "milk_curdling",
        "mix",
        "named_alkaline",
        "nested_rate_admission_contracts",
        "neutral_blank_note_locale",
        "nitrate_decomposition",
        "nitrogen_oxides",
        "nonaqueous",
        "nonaqueous_routing",
        "nonaqueous_solution",
        "nuclear",
        "nuclide_inventory_serde_contracts",
        "nuclide_state_validation_contracts",
        "oil_emulsion",
        "one_value",
        "optical_sample_admission",
        "optical_species_labels",
        "ordinary_delta_state_contracts",
        "org_react",
        "organic_equilibrium_grid",
        "organic_partition",
        "organic_qualitative_tests",
        "owned_solver_reason",
        "paint_colour",
        "paraffin_melt_density",
        "parse_roundtrip",
        "particles_operator",
        "partition_consumer_admission",
        "permanganate",
        "peroxide_heat_basis",
        "peroxide_iodide_acid_partition",
        "phase_cap_energy",
        "phase_cooling_energy",
        "phase_heat_capacity",
        "phase_owned_transfers",
        "phase_routes",
        "phase_transfer_resolution",
        "phase_typed_withdraw",
        "phase_without_aqueous",
        "physical_solid_settling",
        "plain_words",
        "plastics",
        "potential_redox",
        "precision_tiers",
        "prepared_kitchen_objects",
        "prepared_material_identity",
        "pressure_boiling",
        "proportional_transfer",
        "protein_denaturation",
        "proven_input_alias",
        "react_diagnostics",
        "redox_species",
        "redox_titrimetry",
        "refusal_locale",
        "refusal_missing_vessel",
        "refusal_preflight_atomicity",
        "registry_applicability_runtime_route_contracts",
        "registry_consistent_phase_selection_contracts",
        "registry_loader_applicability_contracts",
        "registry_loader_phase_selection_contracts",
        "registry_loader_property_contracts",
        "registry_loader_unit_contracts",
        "registry_neutral_zero_cp_contracts",
        "registry_scaled_pack_metadata_contracts",
        "registry_snapshot",
        "registry_unit_alias_equivalence_contracts",
        "remove_vessel",
        "render_locale",
        "repeated_honesty",
        "required_solid_solution_contracts",
        "required_solver_conservation_contracts",
        "required_solver_ledger_boundaries",
        "required_solver_ledger_supplement",
        "required_solver_policy_controls",
        "residue_heat_capacity",
        "resistivity",
        "reviewed_transition_points",
        "routing_locale",
        "safety_veto_atomicity",
        "scene_authority",
        "scene_bulk_objects",
        "scene_golden",
        "scene_numbers",
        "selectivity",
        "senses",
        "separation_receivers",
        "signed_cell_leads",
        "silver_metathesis",
        "solid_reagent_dissolution",
        "solid_solution",
        "solid_solution_aggregate_validity",
        "solid_solution_state_contracts",
        "solvent_electrolysis_balance",
        "solver_boundary_contracts",
        "solver_electrode_schema_contracts",
        "solver_snapshot_contracts",
        "solver_snapshot_edit_contracts",
        "solver_stack_atomic_contracts",
        "solver_transactions",
        "spark_flame",
        "spill_breakage",
        "spill_persistence",
        "starch_iodine",
        "states",
        "still_refusal_diagnostics",
        "stirring",
        "stock",
        "stock_precision_contracts",
        "stock_refusal_short_circuit",
        "stock_solutions",
        "stocking_phase",
        "strong_reserve_coverage",
        "sucrose_dissolution",
        "suite",
        "sulfur_iv_coupling",
        "sunscreen",
        "surface",
        "surface_spread",
        "terminal_command_grammar",
        "thermal_chemistry",
        "thermal_decomp",
        "thermometer_latent_qualifier",
        "titration_trial_admission_contracts",
        "titration_trial_publication_contracts",
        "transition_points_any_phase",
        "transitions_beyond_water",
        "transport",
        "transport_effluent_ownership",
        "transport_feed_ledger",
        "transport_reservoir_source_term",
        "transport_source_withdrawal",
        "transport_surface_reequilibration",
        "transport_verb",
        "unresolved_material_mass",
        "uvvis_absorptivity",
        "vegetable_oil_layers",
        "vitamin_c",
        "water_fusion_authority",
        "water_input_alias",
        "watercolour_revision",
        "withdrawal_trace",
        "yaml_mechanism_parser_contracts",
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
