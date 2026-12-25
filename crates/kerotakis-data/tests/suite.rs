//! Consolidated integration test binary.
//!
//! Cargo compiles every top-level `tests/*.rs` into its own statically linked
//! executable. Grouping tests here via `#[path = ...]` keeps every file at
//! its original path while linking one binary instead of dozens/hundreds.

#[path = "adapter_quarantine.rs"]
mod adapter_quarantine;
#[path = "chebi_adapter.rs"]
mod chebi_adapter;
#[path = "fluid_parameters.rs"]
mod fluid_parameters;
#[path = "import_pipeline.rs"]
mod import_pipeline;
#[path = "phase_properties.rs"]
mod phase_properties;
#[path = "provenance_lint.rs"]
mod provenance_lint;
#[path = "pubchem_adapter.rs"]
mod pubchem_adapter;
#[path = "quarantine_cli.rs"]
mod quarantine_cli;
#[path = "registry_parity.rs"]
mod registry_parity;
#[path = "registry_property_admission_contracts.rs"]
mod registry_property_admission_contracts;
#[path = "registry_round_trip.rs"]
mod registry_round_trip;
#[path = "schema.rs"]
mod schema;
#[path = "units.rs"]
mod units;
#[path = "usda_adapter.rs"]
mod usda_adapter;

#[test]
fn all_integration_test_files_are_wired() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let wired: std::collections::BTreeSet<&str> = [
        "adapter_quarantine",
        "chebi_adapter",
        "fluid_parameters",
        "import_pipeline",
        "phase_properties",
        "provenance_lint",
        "pubchem_adapter",
        "quarantine_cli",
        "registry_parity",
        "registry_property_admission_contracts",
        "registry_round_trip",
        "schema",
        "suite",
        "units",
        "usda_adapter",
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
    assert!(missing.is_empty(), "unwired integration test files in {}: {missing:?} — add them to tests/suite.rs or Cargo.toml [[test]]", dir.display());
}
