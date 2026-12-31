use std::collections::BTreeSet;
use std::process::Command;

#[test]
fn curiosity_smoke_routes_without_crashing() {
    let output = Command::new(env!("CARGO_BIN_EXE_kero"))
        .args(["coverage", "curiosity", "--smoke", "--check", "--json"])
        .output()
        .expect("run kero coverage curiosity");
    // The report is on STDOUT and the failure message printed only
    // stderr, so a drifting row failed this test with an empty panic and
    // the one artefact that says WHICH row was thrown away. `--check`
    // exits non-zero on drift, so this assertion is the one that fires
    // first and it has to carry the evidence.
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("one JSON coverage report");
    assert_eq!(report["prompts"].as_array().map(Vec::len), Some(16));
    assert_eq!(report["unmet_requirements"], 0);
    assert_eq!(report["failures"].as_array().map(Vec::len), Some(0));
    let drift = report["baseline_drift"].as_array().expect("drift array");
    assert!(
        drift.is_empty(),
        "baseline drift:\n{}",
        serde_json::to_string_pretty(drift).unwrap_or_default()
    );
    // The dispositions the smoke set exercises, as an EXACT set rather
    // than a floor.
    //
    // It used to be all five, and the fifth was `missing`, carried by
    // `bio-069` (yoghurt). That row stopped being `missing` when
    // `whole_milk` resolved its diffusible mineral buffer: milk became a
    // characterised solution, so the pH meter at the end of that script
    // succeeds instead of refusing. See the fourteenth refresh note in
    // tests/coverage/curiosity-v1/README.md — the row is NOT thereby
    // answered, and the note says so at length.
    //
    // No replacement exists. Two `missing` rows are left in the whole
    // corpus, `aq-085` and `mat-054`. `aq-085` carries `expected =
    // "computed"`, so putting it into the smoke set would trip the
    // `unmet_requirements == 0` assertion above — `missing` is the bottom
    // of the grade scale and meets no floor, which is the one place the
    // floor rule of 2026-09-08 is deliberately as strict as the equality
    // rule it replaced. That assertion is the one that says the smoke set
    // holds no open gaps. `mat-054` declares no expectation at all, so it
    // would slip past the assertion while adding a `missing` row that
    // states nothing about the engine — which is not a gate either. A
    // `missing` row that could sit here would have to be one the corpus
    // requires to stay silent, and `lint` rejects those at load.
    //
    // `aq-053` (bleach) used to be named here as the third. It computes
    // as of 2026-09-07: llnl.dat defines the hypochlorite couple and
    // `databases::minteq_v4()` borrows its pKa, so a diluted bleach reads
    // pH 9.8 instead of being refused on a claim about the shipped
    // databases that was never true.
    //
    // Making the set EXACT is what keeps this a gate rather than a
    // weakened one: a smoke row that falls to `missing` now fails here,
    // where under "at least one of each" it would have passed as long as
    // some other row was still missing. `missing` itself stays covered by
    // the full `coverage curiosity --check`, which runs in CI beside this
    // and holds `aq-085` and `mat-054`.
    let exercised: BTreeSet<&str> = report["by_observed"]
        .as_object()
        .expect("the report counts its dispositions")
        .iter()
        .filter(|(_, count)| count.as_u64().is_some_and(|count| count > 0))
        .map(|(disposition, _)| disposition.as_str())
        .collect();
    assert_eq!(
        exercised,
        BTreeSet::from(["boundary", "computed", "curated", "qualitative"]),
        "the smoke set's dispositions moved"
    );

    let repeated = Command::new(env!("CARGO_BIN_EXE_kero"))
        .args(["coverage", "curiosity", "--smoke", "--check", "--json"])
        .output()
        .expect("repeat coverage report");
    assert!(repeated.status.success());
    assert_eq!(
        output.stdout, repeated.stdout,
        "JSON report must be byte-stable"
    );
}

#[test]
fn curiosity_check_rejects_a_synthetic_routing_regression() {
    let baseline = include_str!("../../../tests/coverage/curiosity-v1/baseline.toml");
    let original = "id = \"aq-003\"\nowning_task = \"EXP-17\"\noutcome = \"computed\"";
    let changed = "id = \"aq-003\"\nowning_task = \"EXP-17\"\noutcome = \"missing\"";
    assert!(baseline.contains(original));
    let path = std::env::temp_dir().join(format!(
        "kerotakis-curiosity-regression-{}.toml",
        std::process::id()
    ));
    std::fs::write(&path, baseline.replacen(original, changed, 1)).expect("write test baseline");

    let output = Command::new(env!("CARGO_BIN_EXE_kero"))
        .args([
            "coverage",
            "curiosity",
            "--smoke",
            "--check",
            "--json",
            "--baseline",
            path.to_str().expect("UTF-8 temp path"),
        ])
        .output()
        .expect("run regressed coverage report");
    std::fs::remove_file(&path).expect("remove test baseline");

    assert!(!output.status.success(), "regression must fail --check");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON report");
    let drift = report["baseline_drift"].as_array().expect("drift array");
    assert_eq!(
        drift.len(),
        1,
        "one injected regression, one drift line — got:\n{}",
        serde_json::to_string_pretty(drift).unwrap_or_default()
    );
    assert_eq!(drift[0]["id"], "aq-003");
    assert_eq!(drift[0]["kind"], "changed");
}

#[test]
#[ignore = "scheduled native curiosity corpus"]
fn curiosity_full_reports_every_prompt_or_failure() {
    let output = Command::new(env!("CARGO_BIN_EXE_kero"))
        .args(["coverage", "curiosity", "--check", "--json"])
        .output()
        .expect("run full curiosity corpus");
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON report");
    let classified = report["prompts"].as_array().map(Vec::len).unwrap_or(0);
    let failed = report["failures"].as_array().map(Vec::len).unwrap_or(0);
    assert_eq!(classified + failed, 500);
    assert_eq!(failed, 7, "known failures are pinned by the baseline");
    assert_eq!(report["baseline_drift"].as_array().map(Vec::len), Some(0));
}

#[test]
fn phase_coverage_returns_structured_routes_only_for_registry_solids() {
    let report = |key| {
        Command::new(env!("CARGO_BIN_EXE_kero"))
            .args(["coverage", "phases", key])
            .output()
            .unwrap()
    };
    let zinc = report("Zn(OH)2");
    assert!(zinc.status.success());
    let json: serde_json::Value = serde_json::from_slice(&zinc.stdout).unwrap();
    assert_eq!(json["databases"][0]["input_phase"], "Zn(OH)2-a");
    assert_eq!(json["databases"][2]["input_phase"], "Zn(OH)2-a");
    let unknown = report("unknown-solid");
    assert_eq!(unknown.status.code(), Some(2));
    assert!(unknown.stdout.is_empty());
}

#[test]
fn phase_coverage_shows_the_salt_curve_for_dry_and_hydrated_forms() {
    let report = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kero"))
            .args(["coverage", "phases"])
            .args(args)
            .output()
            .unwrap()
    };
    let get = |args: &[&str]| -> serde_json::Value {
        let out = report(args);
        assert!(out.status.success(), "{args:?}");
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let copper = get(&["CuSO4"]);
    let curve = &copper["salt_curve"];
    assert_eq!(curve["crystal"], "chalcanthite");
    assert_eq!(curve["source"], "ict-1928-4");
    assert_eq!(curve["temperature_c"], 25.);
    assert!((curve["mol_per_kg_water"].as_f64().unwrap() - 1.408).abs() < 1e-10);
    assert_eq!(get(&["chalcanthite"])["salt_curve"], *curve);
    let warm = get(&["ZnSO4", "--curve-c", "40"]);
    assert_eq!(warm["salt_curve"]["crystal"], "ZnSO4·6H2O");
    assert!(get(&["Zn(OH)2"]).get("salt_curve").is_none());
    for args in [
        ["Zn(OH)2", "--curve-c", "25"],
        ["CuSO4", "--curve-c", "NaN"],
        ["CuSO4", "--curve-c", "inf"],
        ["CuSO4", "--curve-c", "150"],
        ["CuSO4", "--curve-c", "-10"],
        ["CuSO4", "--unknown", "25"],
    ] {
        let out = report(&args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty());
    }
}
