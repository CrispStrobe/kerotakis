//! Put each database's solids where the measured solubility is.
//!
//! A saturated solution of a very soluble salt is far more concentrated than
//! the activity models of the dilute databases were fitted for, so the tabled
//! solubility product saturates them at the wrong place or never. For every
//! registry salt with a sourced solubility this poses that saturated solution
//! at 20 °C in each database that has the solid, reads the saturation index,
//! and shifts log K by it: the database's own model then saturates at the
//! measured amount. The heat of dissolution is left as it is.
//!
//! Usage: cargo run -p kerotakis-phreeqc --bin generate-solubility-anchors -- [--check]

fn main() {
    let check = std::env::args().any(|arg| arg == "--check");
    if let Err(problem) = kerotakis_phreeqc::solubility_anchor::generate(check) {
        eprintln!("{problem}");
        std::process::exit(1);
    }
}
