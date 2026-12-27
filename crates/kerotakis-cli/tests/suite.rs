//! Consolidated integration test binary.
//!
//! Cargo compiles every top-level `tests/*.rs` into its own statically linked
//! executable. Grouping tests here via `#[path = ...]` keeps every file at
//! its original path while linking one binary instead of dozens/hundreds.

#[path = "acceptance_corpus_production_path.rs"]
mod acceptance_corpus_production_path;
#[path = "browser_snapshot.rs"]
mod browser_snapshot;
#[path = "cabinet.rs"]
mod cabinet;
#[path = "chart.rs"]
mod chart;
#[path = "cli_locale.rs"]
mod cli_locale;
#[path = "corpus_perturbation.rs"]
mod corpus_perturbation;
#[path = "engine_refusals.rs"]
mod engine_refusals;
#[path = "fit.rs"]
mod fit;
#[path = "haloform_indicators.rs"]
mod haloform_indicators;
#[path = "headspace_json.rs"]
mod headspace_json;
#[path = "heldout.rs"]
mod heldout;
#[path = "json_contract.rs"]
mod json_contract;
#[path = "lessons_replay.rs"]
mod lessons_replay;
#[path = "licence_consistency.rs"]
mod licence_consistency;
#[path = "localised_transcripts.rs"]
mod localised_transcripts;
#[path = "mcp.rs"]
mod mcp;
#[path = "mechanism.rs"]
mod mechanism;
#[path = "metamorphic.rs"]
mod metamorphic;
#[path = "nitrate_decomposition.rs"]
mod nitrate_decomposition;
#[path = "perturbation.rs"]
mod perturbation;
#[path = "plan_figures.rs"]
mod plan_figures;
#[path = "polarization_cli.rs"]
mod polarization_cli;
#[path = "protocol_conformance.rs"]
mod protocol_conformance;
#[path = "provenance.rs"]
mod provenance;
#[path = "quest.rs"]
mod quest;
#[path = "run_lang.rs"]
mod run_lang;
#[path = "study.rs"]
mod study;
#[path = "study_mc.rs"]
mod study_mc;
#[path = "sweep_minor_20261128.rs"]
mod sweep_minor_20261128;
#[path = "thermal_boundary_inventory.rs"]
mod thermal_boundary_inventory;

#[test]
fn all_integration_test_files_are_wired() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let wired: std::collections::BTreeSet<&str> = [
        "acceptance_corpus_production_path",
        "browser_snapshot",
        "cabinet",
        "chart",
        "cli_locale",
        "corpus_perturbation",
        "curiosity",
        "engine_refusals",
        "fit",
        "haloform_indicators",
        "headspace_json",
        "heldout",
        "json_contract",
        "lessons_replay",
        "licence_consistency",
        "localised_transcripts",
        "mcp",
        "mechanism",
        "metamorphic",
        "nitrate_decomposition",
        "perturbation",
        "plan_figures",
        "polarization_cli",
        "protocol_conformance",
        "provenance",
        "quest",
        "run_lang",
        "study",
        "study_mc",
        "suite",
        "sweep_minor_20261128",
        "thermal_boundary_inventory",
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
