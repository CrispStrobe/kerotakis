//! Lumps of mineral dissolve over time, and lose only what they release.
#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

struct Run {
    bench: Bench,
    reported: f64,
}

/// Run a script; `reported` sums the lump dissolution it announced.
fn run(script: &str) -> Run {
    let mut bench = Bench::new();
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    let mut reported = 0.0;
    for line in script.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let op = kerotakis_core::script::parse_op(line).unwrap().unwrap();
        for event in bench.step_with(op, &mut stack, &PermissiveScreen).unwrap() {
            if let Event::Reacted {
                reaction, moles, ..
            } = event
            {
                if reaction.starts_with("mineral-dissolution:") {
                    reported += moles.0;
                }
            }
        }
    }
    Run { bench, reported }
}

impl Run {
    fn moles(&self, key: &str, phase: Option<Phase>) -> f64 {
        self.bench
            .vessel(VesselId(0))
            .unwrap()
            .contents
            .iter()
            .filter(|p| p.species.0 == key && phase.is_none_or(|x| x == p.phase))
            .map(|p| p.moles.0)
            .sum()
    }

    /// Moles of an element over every phase.
    fn element(&self, symbol: &str) -> f64 {
        self.bench
            .vessel(VesselId(0))
            .unwrap()
            .contents
            .iter()
            .filter_map(|p| {
                let data = species::lookup_key(&p.species.0)?;
                let formula = stoich::parse_formula(data.formula).ok()?;
                Some(formula.counts.get(symbol).copied().unwrap_or(0.0) * p.moles.0)
            })
            .sum()
    }

    fn solid(&self, key: &str) -> f64 {
        self.moles(key, Some(Phase::Solid))
    }
}

fn chalk(grams: f64) -> f64 {
    grams / species::lookup_key("CaCO3").unwrap().molar_mass
}

fn chips(acid: &str, tail: &str) -> f64 {
    let run = run(&format!("{acid}\nadd v1 marble_chips 5g\n{tail}"));
    chalk(5.0) - run.solid("CaCO3")
}

const HCL: &str = "add v1 water 100mL\nadd v1 HCl 3g";

/// The solid that goes missing is the solid the step announced, once.
/// Halite and gypsum also dissolve through a solubility row; a released
/// amount must not be charged to the lump again there.
#[test]
fn a_lump_loses_what_it_reports() {
    for key in ["NaCl", "gypsum"] {
        let run = run(&format!(
            "add v1 {key} 5g\ngrind v1 {key} 3000um\nadd v1 water 100mL\nwait 60s\nwait 60s"
        ));
        let lost = 5.0 / species::lookup_key(key).unwrap().molar_mass - run.solid(key);
        assert!(run.reported > 1e-6, "{key} dissolves");
        assert!(
            (lost - run.reported).abs() < 1e-6 * lost,
            "{key}: lost {lost}, reported {}",
            run.reported
        );
    }
}

#[test]
fn calcium_and_carbon_are_conserved_in_a_sealed_vessel() {
    let run = run(
        "add v1 water 100mL\nadd v1 HCl 0.5g\nadd v1 marble_chips 5g\nseal v1 400mL\nwait 60s\nwait 600s",
    );
    let added = chalk(5.0);
    for symbol in ["Ca", "C"] {
        let have = run.element(symbol);
        // The sealed air brings its own trace of carbon dioxide.
        assert!((have - added).abs() < 1e-5, "{symbol}: {have} of {added}");
    }
}

#[test]
fn nothing_dissolves_before_time_passes() {
    assert!(chips(HCL, "").abs() < 1e-9);
}

#[test]
fn acid_strength_temperature_stirring_and_grain_order_the_rate() {
    let base = chips(HCL, "wait 60s");
    assert!(chips("add v1 white_vinegar_5_percent 100mL", "wait 60s") < 0.2 * base);
    assert!(chips("add v1 water 100mL\nadd v1 HCl 0.3g", "wait 60s") < 0.2 * base);
    assert!(chips("add v1 water 100mL @ 50C\nadd v1 HCl 3g", "wait 60s") > 1.2 * base);
    // A fizzing stone stirs its own acid, so the bar adds less than it does in
    // acid too weak for bubbles.
    let gain = |acid: &str| chips(acid, "stir v1 300 60") / chips(acid, "wait 60s");
    let (still, fizzing) = (gain("add v1 water 100mL\nadd v1 HCl 0.15g"), gain(HCL));
    assert!(still > 2.0, "{still}");
    assert!(fizzing > 1.2 && fizzing < still, "{fizzing} {still}");
    let grains = run(&format!(
        "add v1 CaCO3 5g\ngrind v1 CaCO3 500um\n{HCL}\nwait 60s"
    ));
    assert!(chalk(5.0) - grains.solid("CaCO3") > 5.0 * base);
}

/// Mass lost by marble chips in 10 mL of acid at 17 °C: Queensland Studies
/// Authority, Chemistry 2007 sample assessment (2014), table 1, as the share of
/// the carbon dioxide the acid can give. The report names neither the mass nor
/// the size of its chips; 5 g of 3 and 6 mm are assumed.
#[test]
fn marble_keeps_the_pace_of_a_measured_series() {
    let measured = [
        (1.5, 3000, [0.28, 0.72, 0.81]),
        (1.5, 6000, [0.22, 0.51, 0.66]),
        (3.0, 3000, [0.27, 0.87, 0.94]),
        (3.0, 6000, [0.10, 0.52, 0.74]),
    ];
    for (molar, size, shares) in measured {
        for (seconds, share) in [15, 60, 120].into_iter().zip(shares) {
            let moles = molar / 100.0;
            let used = chips(
                &format!("add v1 water 10mL @ 17C\nadd v1 HCl {moles}mol"),
                &format!("grind v1 CaCO3 {size}um\nwait {seconds}s"),
            );
            let ours = used / (moles / 2.0);
            // The first reading of the coarse chips in 3 mol/L acid is an
            // outlier by the report's own account.
            if (molar, size, seconds) != (3.0, 6000, 15) {
                assert!(
                    (0.5..2.0).contains(&(ours / share)),
                    "{molar} mol/L, {size} um, {seconds} s: {ours:.2} not {share}"
                );
            }
        }
    }
}

/// How a wait is cut up is not chemistry.
#[test]
fn two_half_waits_equal_one_wait() {
    let whole = chips(HCL, "wait 300s");
    let halves = chips(HCL, "wait 150s\nwait 150s");
    assert!((halves / whole - 1.0).abs() < 0.03, "{whole} {halves}");
}

/// Nor is it in a hot vessel, which the room cools by and by.
#[test]
fn a_hot_wait_equals_its_halves() {
    let hot = "add v1 water 100mL\nadd v1 CH3COOH 0.05mol\nheat v1 15kJ";
    let whole = chips(hot, "wait 20min");
    let halves = chips(hot, "wait 10min\nwait 10min");
    println!("{whole} {halves}");
    assert!((halves / whole - 1.0).abs() < 0.03, "{whole} {halves}");
}

/// Powder keeps dissolving within the step that wets it.
#[test]
fn powder_is_unchanged() {
    let run = run(&format!("{HCL}\nadd v1 CaCO3 5g"));
    assert!(run.solid("CaCO3") < 0.2 * chalk(5.0));
    assert_eq!(run.reported, 0.0);
}
