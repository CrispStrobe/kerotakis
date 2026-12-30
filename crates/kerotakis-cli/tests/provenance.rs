//! The repository provenance policy is executable through the public CLI.

use std::io::Write;
use std::process::Command;

fn repository_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn repository_source_manifest_passes_the_live_gate() {
    let root = repository_root();
    let out = Command::new(env!("CARGO_BIN_EXE_kero"))
        .args([
            "provenance",
            "lint",
            "--manifest",
            root.join("provenance/sources.toml").to_str().unwrap(),
            "--root",
            root.to_str().unwrap(),
        ])
        .output()
        .expect("kero provenance lint runs");

    assert!(
        out.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    // Three quarantine snapshots now sit beside eleven distributed sources:
    // BRD-011's ChEBI identity slice (CC BY 4.0, release 253), BRD-013's USDA
    // FoodData Central Foundation Foods release, and BRD-010's PubChem PUG
    // REST snapshot. All three are committed for reproducibility and ship in
    // nothing, so the source count rises while the distributed count does not.
    // Pinning the two numbers separately is the point: a quarantine record
    // that quietly became a distributed one would move the second number and
    // fail here.
    // The audit adds three reviewed distributed data slices: USBM reference
    // complexes, Sander HBr uptake, and USCG solvent properties. Keep this
    // independent approval count explicit rather than deriving it from the
    // manifest under test and accidentally approving lane changes.
    // Goldberg & Parker (1985, J. Res. NBS 90) adds the distributed S(IV)
    // aqueous/SO2(g) slice: 15 sources, 12 distributed.
    // The mineral rate parameters in USGS phreeqc_rates.dat and the CHRIS
    // vapour pressures add two more distributed slices: 17 and 14.
    // The NBS tables supply the copper and nickel ammines, the metal oxalates and the
    // densities of spirits: 21, 18.
    // The spirits then moved into the table of mixed liquids, whose rows carry
    // their source and licence themselves, and silver iodate joined: 21, 18.
    // The zinc ammines came from the NBS tables: 22, 19.
    // USCG flammability and the native zinc eutectic test fixture: 24, 21.
    // Both CC BY foam table extracts are oracle-only. Neither ships.
    assert!(stdout.contains("26 sources valid"), "{stdout}");
    assert!(stdout.contains("21 distributed"), "{stdout}");
}

#[test]
fn command_rejects_a_non_allowlisted_runtime_source() {
    let root = repository_root();
    let temp = std::env::temp_dir().join(format!("kero-provenance-{}", std::process::id()));
    std::fs::create_dir_all(&temp).unwrap();
    let path = temp.join("sources.toml");
    let mut file = std::fs::File::create(&path).unwrap();
    writeln!(
        file,
        r#"schema = 1
policy = "store-permissive-v1"
scope = "integration test"

[[source]]
id = "share-alike-data"
name = "ShareAlike data"
kind = "data"
lane = "runtime-data"
decision = "approved"
licence = "CC-BY-SA-4.0"
origin = "https://example.invalid/data"
terms = "https://example.invalid/terms"
copyright = "Example"
retrieved = "2026-08-20"
attribution = "Example"
paths = ["Cargo.toml"]
allowed_outputs = ["runtime-data"]
targets = ["web"]
reviewer = "test"

[[source.checksum]]
path = "Cargo.toml"
sha256 = "f4f979ec38b2f5b113a223eee6b4e3ce0a70838e78735ca69cdf6871c02556e4""#
    )
    .unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_kero"))
        .args([
            "provenance",
            "lint",
            "--manifest",
            path.to_str().unwrap(),
            "--root",
            root.to_str().unwrap(),
        ])
        .output()
        .expect("kero provenance lint runs");

    assert!(!out.status.success());
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("CC-BY-SA-4.0"), "{stderr}");
    assert!(stderr.contains("not directly includable"), "{stderr}");
    std::fs::remove_dir_all(temp).ok();
}
