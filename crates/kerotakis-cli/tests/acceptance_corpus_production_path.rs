//! Corpus cases e21 and n31-n34 through the same entry point production
//! uses: the `kero run --json` binary on the corpus's own scripts
//! (data/acceptance/acceptance-corpus-v1.json), not an internal solver call.
//!
//! #964 fixed these in unit tests that the REST route never reached: the
//! sucrose freeze ran through the coupled phase solve, which re-froze the
//! boundary state for 32 passes and rolled the whole step back, and the
//! crucible tests accepted a molten product on a 1 kJ dose while the corpus
//! heats 10 kJ into a crucible whose porcelain was not counted.
//!
//! n34 (KClO3 + MnO2, 5 kJ) is not here: with the porcelain counted 5 kJ
//! lifts crucible and charge to about 250 C, below the 350 C catalysed onset
//! the salt_decomposition row cites, so no KCl is the physical answer to
//! that dose.

use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static CASE: AtomicUsize = AtomicUsize::new(0);

fn corpus_script(id: &str) -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/acceptance/acceptance-corpus-v1.json"
    );
    let corpus: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    corpus["experiments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("corpus has {id}"))["script"]
        .as_str()
        .unwrap()
        .to_string()
}

fn run(script: &str) -> Vec<serde_json::Value> {
    let dir = std::env::temp_dir().join(format!(
        "kero-corpus-{}-{}",
        std::process::id(),
        CASE.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let lab = dir.join("case.lab");
    std::fs::write(&lab, script).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_kero"))
        .args(["run", lab.to_str().unwrap(), "--json"])
        .output()
        .expect("kero runs");
    assert!(
        out.status.success(),
        "script failed:\n{script}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let steps = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).expect("every line is JSON"))
        .collect();
    std::fs::remove_dir_all(&dir).ok();
    steps
}

/// The N-th vessel (1-based, as the corpus counts) after the last step.
fn vessel(steps: &[serde_json::Value], n: usize) -> serde_json::Value {
    // A final inspect returns only the named vessel. Its ID is stable
    // even when its index in the inspection output changes.
    steps
        .iter()
        .rev()
        .flat_map(|step| step["bench"]["vessels"].as_array().into_iter().flatten())
        .find(|vessel| vessel["id"] == n - 1)
        .unwrap_or_else(|| panic!("v{n} missing from the run"))
        .clone()
}

fn moles(v: &serde_json::Value, species: &str, phase: &str) -> f64 {
    v["contents"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["species"] == species && c["phase"] == phase)
        .map(|c| c["moles"].as_f64().unwrap())
        .sum()
}

fn solver_failed(steps: &[serde_json::Value]) -> Vec<serde_json::Value> {
    steps
        .iter()
        .flat_map(|s| s["events"].as_array().cloned().unwrap_or_default())
        .filter(|e| e["event"] == "solver_failed")
        .collect()
}

#[test]
fn e21_sugar_solution_forms_ice_when_cooled() {
    let steps = run(&corpus_script("e21"));
    let v = vessel(&steps, 1);
    let ice = moles(&v, "water", "solid");
    let t_c = v["temperature"].as_f64().unwrap() - 273.15;
    assert!(
        solver_failed(&steps).is_empty(),
        "{:?}",
        solver_failed(&steps)
    );
    // 25 kJ out of 50 mL water: about 5 kJ to 0 C, then latent heat of
    // 6.01 kJ/mol freezes most of the 2.77 mol. A supercooled liquid at
    // -81.6 C with no ice is what this used to report.
    assert!(ice > 0.5, "ice {ice} mol at {t_c:.1} C: {}", v["contents"]);
    assert!(t_c < -1.86 && t_c > -60.0, "{t_c:.1} C");
}

#[test]
fn crucible_decompositions_leave_their_solid_products() {
    for (id, product, min) in [
        ("n31", "CuO", 0.009),
        ("n32", "Na2CO3", 0.009),
        ("n33", "PbO", 0.0045),
    ] {
        let steps = run(&corpus_script(id));
        let v = vessel(&steps, 2);
        let t_c = v["temperature"].as_f64().unwrap() - 273.15;
        assert!(
            moles(&v, product, "solid") >= min,
            "{id}: {product} solid < {min} at {t_c:.0} C: {}",
            v["contents"]
        );
        // A Bunsen-heated porcelain crucible does not carry its charge to
        // the 1500 C flame: the porcelain takes the larger share.
        assert!(t_c < 1000.0, "{id}: {t_c:.0} C");
    }
}
