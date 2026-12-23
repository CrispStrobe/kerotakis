//! Hydrogen sulfite bleaches anthocyanin reversibly, in a beaker as on paper.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// The bench after the script, and the vessel with the dye in it.
fn run(script: &str) -> Bench {
    let mut bench = Bench::new();
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    for line in script.lines() {
        let op = kerotakis_core::script::parse_op(line)
            .expect("parse")
            .expect("a known verb");
        bench
            .step_with(op, &mut stack, &PermissiveScreen)
            .expect("step");
    }
    bench
}

fn bleached(script: &str) -> f64 {
    let bench = run(script);
    let vessel = bench.vessels.iter().rfind(|v| !v.contents.is_empty());
    anthocyanin_sulfite::bleached_fraction(vessel.expect("a filled vessel"))
}

const JUICE: &str = "add v1 water 100mL\nadd v1 anthocyanin 0.00001mol";

#[test]
fn weak_acid_bleaches_and_alkali_does_not() {
    assert!(bleached(&format!("{JUICE}\nadd v1 SO2 0.001mol")) > 0.98);
    assert!(bleached(&format!("{JUICE}\nadd v1 NaHSO3 0.001mol")) > 0.95);
    assert!(bleached(&format!("{JUICE}\nadd v1 Na2SO3 0.001mol")) < 0.05);
}

/// [adduct] = K [flavylium] [HSO3-]. The wait lets the engine divide the
/// sulfur dioxide that the acid set free.
#[test]
fn the_shares_obey_the_constant() {
    let bench = run(&format!(
        "{JUICE}\nadd v1 SO2 0.00002mol\nadd v1 HCl 0.01mol\nwait 1s"
    ));
    let vessel = bench.vessel(VesselId(0)).unwrap();
    let molar = |key: &str| vessel.moles_of(&SpeciesId::new(key)).0 / vessel.liquid_volume().0;
    let ph = vessel.solution.as_ref().unwrap().ph;
    let red = indicator::lookup_ladder("anthocyanin")
        .unwrap()
        .fractions(ph)[0];
    let k = molar("anthocyanin_sulfonate") / (red * molar("anthocyanin") * molar("HSO3-"));
    assert!((k / 1.1e5 - 1.0).abs() < 0.05, "{k:e}");
}

#[test]
fn strong_acid_alkali_and_peroxide_give_the_dye_back() {
    let ink = format!("{JUICE}\nadd v1 SO2 0.00005mol");
    let before = bleached(&ink);
    assert!(before > 0.8, "{before}");
    assert!(bleached(&format!("{ink}\nadd v1 HCl 0.2mol")) < 0.5 * before);
    assert!(bleached(&format!("{ink}\nadd v1 NaOH 0.002mol")) < 0.05);
    assert!(bleached(&format!("{ink}\nadd v1 H2O2 0.001mol\nwait 1min")) < 0.05);
}

#[test]
fn paper_follows_the_same_rule_as_a_beaker() {
    let beaker =
        bleached("add v1 water 0.5mL\nadd v1 anthocyanin 0.000001mol\nadd v1 SO2 0.00001mol");
    let paper = bleached(
        "new paper_sheet\nadd v2 water 0.5mL\nadd v2 anthocyanin 0.000001mol\nadd v2 SO2 0.00001mol",
    );
    assert!(
        beaker > 0.9 && (beaker - paper).abs() < 0.01,
        "{beaker} {paper}"
    );
}

#[test]
fn metabisulfite_dissolves_as_hydrogen_sulfite() {
    let bench = run("add v1 water 100mL\nadd v1 Na2S2O5 0.005mol");
    let vessel = bench.vessel(VesselId(0)).unwrap();
    let sulfur: f64 = ["SO2", "HSO3-", "SO3-2"]
        .iter()
        .map(|key| vessel.moles_of(&SpeciesId::new(key)).0)
        .sum();
    assert!((sulfur - 0.01).abs() < 1e-5, "{sulfur}");
    let ph = vessel.solution.as_ref().unwrap().ph;
    assert!((3.8..4.9).contains(&ph), "{ph}");
}

/// As much dye as sulfur dioxide, a millimole each in 90 mL: more than nine
/// tenths of both find each other.
#[test]
fn equal_amounts_bleach_nearly_all() {
    let share = bleached("add v1 water 90mL\nadd v1 anthocyanin 0.001mol\nadd v1 SO2 0.001mol");
    assert!(share > 0.9, "{share}");
}
