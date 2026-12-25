//! Consolidated integration test binary.
//!
//! Cargo compiles every top-level `tests/*.rs` into its own statically linked
//! executable. Grouping tests here via `#[path = ...]` keeps every file at
//! its original path while linking one binary instead of dozens/hundreds.

#[path = "ambient_after_flame.rs"]
mod ambient_after_flame;
#[path = "autoignition.rs"]
mod autoignition;
#[path = "bench_thermal.rs"]
mod bench_thermal;
#[path = "decomposition_class.rs"]
mod decomposition_class;
#[path = "did_not_ignite.rs"]
mod did_not_ignite;
#[path = "dry_reactions_are_the_vendored_file.rs"]
mod dry_reactions_are_the_vendored_file;
#[path = "equilibrium.rs"]
mod equilibrium;
#[path = "gas_mechanism_endpoint.rs"]
mod gas_mechanism_endpoint;
#[path = "heat_capacity_curves_are_the_vendored_file.rs"]
mod heat_capacity_curves_are_the_vendored_file;
#[path = "heat_source_ceiling.rs"]
mod heat_source_ceiling;
#[path = "latent_heats_are_the_vendored_file.rs"]
mod latent_heats_are_the_vendored_file;
#[path = "paid_phase_fractions.rs"]
mod paid_phase_fractions;
#[path = "sulfide_synthesis.rs"]
mod sulfide_synthesis;
#[path = "thermal_boundary_refusal.rs"]
mod thermal_boundary_refusal;
#[path = "vented_products.rs"]
mod vented_products;

#[test]
fn all_integration_test_files_are_wired() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let wired: std::collections::BTreeSet<&str> = [
        "ambient_after_flame",
        "autoignition",
        "bench_thermal",
        "decomposition_class",
        "did_not_ignite",
        "dry_reactions_are_the_vendored_file",
        "equilibrium",
        "gas_mechanism_endpoint",
        "heat_capacity_curves_are_the_vendored_file",
        "heat_source_ceiling",
        "latent_heats_are_the_vendored_file",
        "paid_phase_fractions",
        "suite",
        "sulfide_synthesis",
        "thermal_boundary_refusal",
        "vented_products",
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
