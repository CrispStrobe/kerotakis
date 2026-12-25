//! Consolidated integration test binary.
//!
//! Cargo compiles every top-level `tests/*.rs` into its own statically linked
//! executable. Grouping tests here via `#[path = ...]` keeps every file at
//! its original path while linking one binary instead of dozens/hundreds.

#[path = "distillation_completion.rs"]
mod distillation_completion;
#[path = "flash_gamma.rs"]
mod flash_gamma;
#[path = "ideal_still_diagnostics.rs"]
mod ideal_still_diagnostics;
#[path = "ideal_still_precision.rs"]
mod ideal_still_precision;
#[path = "lle_checked_admission.rs"]
mod lle_checked_admission;
#[path = "lle_unifac.rs"]
mod lle_unifac;
#[path = "overlap_continuity.rs"]
mod overlap_continuity;
#[path = "paired_binary_still.rs"]
mod paired_binary_still;
#[path = "pure_binary_still.rs"]
mod pure_binary_still;
#[path = "pure_ideal_still.rs"]
mod pure_ideal_still;
#[path = "still.rs"]
mod still;
#[path = "still_diagnostics.rs"]
mod still_diagnostics;
#[path = "thermo_oracle.rs"]
mod thermo_oracle;
#[path = "trace_phase_convergence.rs"]
mod trace_phase_convergence;
#[path = "trace_phase_representation.rs"]
mod trace_phase_representation;
#[path = "unifac_admission.rs"]
mod unifac_admission;
#[path = "unifac_checked_refusals.rs"]
mod unifac_checked_refusals;
#[path = "unifac_factor_range.rs"]
mod unifac_factor_range;
#[path = "unifac_factor_reason.rs"]
mod unifac_factor_reason;
#[path = "vle.rs"]
mod vle;

#[test]
fn all_integration_test_files_are_wired() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let wired: std::collections::BTreeSet<&str> = [
        "distillation_completion",
        "flash_gamma",
        "ideal_still_diagnostics",
        "ideal_still_precision",
        "lle_checked_admission",
        "lle_unifac",
        "overlap_continuity",
        "paired_binary_still",
        "pure_binary_still",
        "pure_ideal_still",
        "still",
        "still_diagnostics",
        "suite",
        "thermo_oracle",
        "trace_phase_convergence",
        "trace_phase_representation",
        "unifac_admission",
        "unifac_checked_refusals",
        "unifac_factor_range",
        "unifac_factor_reason",
        "vle",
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
