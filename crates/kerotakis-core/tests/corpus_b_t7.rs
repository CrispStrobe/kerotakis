//! Focused public contracts for the corpus B T7 paper, chromatography and ink
//! tranche. All relations are bounded editorial rules documented in
//! `docs/corpus-b-t7-editorial-provenance.md`.

use kerotakis_core::instrument::MobilePhase;
use kerotakis_core::locality::RegionKind;
use kerotakis_core::ops::{Event, Operator};
use kerotakis_core::render::Register;
use kerotakis_core::script::parse_op;
use kerotakis_core::vessel::{SolutionInfo, Vessel, VesselId};
use kerotakis_core::{
    apparatus_geometry, appearance, paper, render::render_events_in, Bench, Joules, Kelvin, Locale,
    Moles, Phase, SpeciesId,
};

fn run(bench: &mut Bench, line: &str) -> Vec<Event> {
    let op = parse_op(line)
        .unwrap_or_else(|e| panic!("parse {line}: {e}"))
        .expect("an operator");
    bench.step(op).expect("step succeeds")
}

fn put(v: &mut Vessel, key: &str, n: f64, phase: Phase) {
    v.deposit(SpeciesId::new(key), Moles(n), phase);
}

fn solved(v: &mut Vessel, ph: f64) {
    v.solution = Some(SolutionInfo {
        scope: Default::default(),
        solvent_kg: Some(0.01),
        particle_molality: None,
        pe: None,
        redox: Vec::new(),
        ph,
        ionic_strength: 0.01,
        species: Vec::new(),
        provenance: None,
        solvent_activity: None,
    });
}

fn chromatograph_peaks(events: &[Event]) -> Vec<(String, f64, f64)> {
    events
        .iter()
        .find_map(|event| match event {
            Event::Chromatographed { peaks, .. } => Some(
                peaks
                    .iter()
                    .map(|p| (p.species.0.clone(), p.partition_k, p.rf))
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .expect("a chromatogram")
}

#[test]
fn dry_litmus_strips_report_no_change_until_water_is_added() {
    let mut acid = Vessel::new(VesselId(0), "filter_paper_strip");
    put(&mut acid, "litmus", 2.64e-7, Phase::Aqueous);
    put(&mut acid, "citric_acid", 2.6e-5, Phase::Solid);
    let dry = appearance::observe(&acid).words;
    assert!(dry.contains("no red coloration"), "{dry}");
    assert!(dry.contains("without heating or charring"), "{dry}");
    assert!(!dry.contains("appears as a brown char"), "{dry}");
    assert!(!dry.contains("finite aqueous pH is required"), "{dry}");
    put(&mut acid, "water", 0.0111, Phase::Liquid);
    solved(&mut acid, 2.02);
    let wet = appearance::observe(&acid).words;
    assert!(wet.contains("turns red"), "{wet}");

    let mut base = Vessel::new(VesselId(0), "filter_paper_strip");
    put(&mut base, "litmus", 2.64e-7, Phase::Aqueous);
    put(&mut base, "Na2CO3", 1.89e-4, Phase::Solid);
    let dry = appearance::observe(&base).words;
    assert!(dry.contains("no blue coloration"), "{dry}");
    assert!(dry.contains("without heating or charring"), "{dry}");
    put(&mut base, "water", 0.0111, Phase::Liquid);
    solved(&mut base, 11.31);
    let wet = appearance::observe(&base).words;
    assert!(wet.contains("turns blue"), "{wet}");
}

#[test]
fn dry_organic_ink_is_not_charred_until_heat_is_applied() {
    let mut v = Vessel::new(VesselId(0), "paper_sheet");
    put(&mut v, "CH3COOH", 1.67e-4, Phase::Aqueous);
    put(&mut v, "acetate", 8.0e-7, Phase::Aqueous);
    let cold = appearance::observe(&v).words;
    assert!(!cold.contains("brown char"), "{cold}");
    assert!(!cold.contains("heating makes"), "{cold}");

    let id = v.id;
    let before = vec![(id, v.clone())];
    let mut events = Vec::new();
    let heat = Operator::Heat {
        vessel: id,
        energy: Joules(10.0),
        source: None,
    };
    apparatus_geometry::after_step(std::slice::from_mut(&mut v), &heat, &before, &mut events);
    paper::after_step(std::slice::from_mut(&mut v), &heat, &before);
    assert!(v.paper_state.heated);
    let warm = appearance::observe(&v).words;
    assert!(
        warm.contains("brown char") || warm.contains("vinegar writing"),
        "{warm}"
    );
}

#[test]
fn faded_paper_records_separate_colourless_acid_and_alkali_drops() {
    let mut v = Vessel::new(VesselId(0), "filter_paper_strip");
    put(&mut v, "water", 0.0167, Phase::Liquid);
    put(&mut v, "anthocyanin_ox", 1.12e-7, Phase::Aqueous);
    let id = v.id;
    for (species, ph) in [("white_vinegar_5_percent", 4.84), ("Na2CO3", 9.99)] {
        let before = vec![(id, v.clone())];
        // Record the application through the same post-step hook the bench
        // uses, with the local solution pH the bench leaves after the drop.
        if species == "Na2CO3" {
            put(&mut v, "Na2CO3", 1.89e-4, Phase::Aqueous);
        } else {
            put(&mut v, "CH3COOH", 1.7e-5, Phase::Aqueous);
        }
        solved(&mut v, ph);
        paper::after_step(
            std::slice::from_mut(&mut v),
            &Operator::Add {
                vessel: id,
                species: SpeciesId::new(species),
                moles: Moles(1.0e-5),
                at: None,
            },
            &before,
        );
    }
    assert_eq!(v.paper_state.spots.len(), 2);
    assert!(v.paper_state.spots.iter().any(|spot| spot.role == "acid"));
    assert!(v
        .paper_state
        .spots
        .iter()
        .any(|spot| spot.role == "alkaline"));
    let words = appearance::observe(&v).words;
    assert!(
        words.contains("neither a red nor a blue nor a green colour"),
        "{words}"
    );
    assert!(
        words.contains("different parts of the faded test paper"),
        "{words}"
    );
}

#[test]
fn copper_sulfate_writing_is_hidden_wet_invisible_dry_and_ammonia_developed() {
    let mut wet = Vessel::new(VesselId(0), "writing_paper_strip");
    put(&mut wet, "water", 0.0167, Phase::Liquid);
    put(&mut wet, "CuSO4", 1.57e-4, Phase::Aqueous);
    put(&mut wet, "Cu+2", 1.57e-4, Phase::Aqueous);
    put(&mut wet, "SO4-2", 1.57e-4, Phase::Aqueous);
    let words = appearance::observe(&wet).words;
    assert!(words.contains("faint hidden message"), "{words}");
    put(&mut wet, "NH3", 2.33e-4, Phase::Aqueous);
    solved(&mut wet, 8.74);
    let developed = appearance::observe(&wet).words;
    assert!(
        developed.contains("clear deep blue copper-ammonia"),
        "{developed}"
    );

    let mut dry = Vessel::new(VesselId(0), "paper_sheet");
    put(&mut dry, "CuSO4", 1.25e-4, Phase::Solid);
    let words = appearance::observe(&dry).words;
    assert!(
        words.contains("dried copper sulfate writing is invisible"),
        "{words}"
    );
    assert!(
        !words.contains("there is white copper sulfate"),
        "dry copper-sulfate ink must not be painted as a visible white pile: {words}"
    );
}

#[test]
fn paper_strip_look_shows_dye_bands_front_and_water_alcohol_comparison() {
    let mut bench = Bench::new();
    run(&mut bench, "new filter_paper_strip");
    run(&mut bench, "add v2 water 4mL");
    run(&mut bench, "add v2 black_ink 0.05mL");
    let water_look = appearance::observe(bench.vessel(VesselId(1)).unwrap()).words;
    assert!(
        water_look.contains("visible coloured patches"),
        "{water_look}"
    );
    assert!(water_look.contains("solvent front"), "{water_look}");
    let water_events = run(&mut bench, "chromatograph v2");
    let water_peaks = chromatograph_peaks(&water_events);
    assert_eq!(water_peaks.len(), 3, "{water_peaks:?}");
    assert!(water_peaks.iter().all(|(name, _, _)| name != "ethanol"));
    let water_spread = water_peaks
        .iter()
        .map(|(_, _, rf)| *rf)
        .fold(f64::MIN, f64::max)
        - water_peaks
            .iter()
            .map(|(_, _, rf)| *rf)
            .fold(f64::MAX, f64::min);

    run(&mut bench, "new filter_paper_strip");
    run(&mut bench, "add v3 water 4mL");
    run(&mut bench, "add v3 ethanol 3mL");
    run(&mut bench, "add v3 black_ink 0.05mL");
    let mixed_look = appearance::observe(bench.vessel(VesselId(2)).unwrap()).words;
    assert!(mixed_look.contains("water-alcohol"), "{mixed_look}");
    assert!(mixed_look.contains("even better"), "{mixed_look}");
    let mixed_events = run(&mut bench, "chromatograph v3");
    let mixed_peaks = chromatograph_peaks(&mixed_events);
    assert_eq!(mixed_peaks.len(), 3, "{mixed_peaks:?}");
    assert!(
        mixed_peaks.iter().all(|(name, _, _)| name != "ethanol"),
        "mobile-phase ethanol is not an injected sample peak: {mixed_peaks:?}"
    );
    let mixed_spread = mixed_peaks
        .iter()
        .map(|(_, _, rf)| *rf)
        .fold(f64::MIN, f64::max)
        - mixed_peaks
            .iter()
            .map(|(_, _, rf)| *rf)
            .fold(f64::MAX, f64::min);
    assert!(
        mixed_spread > water_spread + 0.02,
        "water-alcohol should widen the black-ink separation: water {water_spread}, mixed {mixed_spread}"
    );
}

#[test]
fn felt_tip_inks_run_in_their_own_tracks_and_change_runner_speeds() {
    let mut bench = Bench::new();
    run(&mut bench, "new filter_paper_strip");
    for line in [
        "add v2 water 4mL",
        "add v2 violet_ink 0.02mL",
        "add v2 blue_marker_ink 0.02mL",
        "add v2 black_marker_ink_a 0.02mL",
    ] {
        run(&mut bench, line);
    }
    let water = appearance::observe(bench.vessel(VesselId(1)).unwrap()).words;
    assert!(water.contains("own tracks"), "{water}");
    assert!(water.contains("separate visible coloured bands"), "{water}");

    run(&mut bench, "new filter_paper_strip");
    for line in [
        "add v3 water 4mL",
        "add v3 ethanol 3mL",
        "add v3 violet_ink 0.02mL",
        "add v3 blue_marker_ink 0.02mL",
        "add v3 black_marker_ink_a 0.02mL",
    ] {
        run(&mut bench, line);
    }
    let mixed = appearance::observe(bench.vessel(VesselId(2)).unwrap()).words;
    assert!(mixed.contains("move more slowly"), "{mixed}");
    assert!(mixed.contains("move faster"), "{mixed}");
    assert!(
        mixed.contains("which runners move faster changes"),
        "{mixed}"
    );
}

#[test]
fn permanent_marker_stays_at_origin_in_water_and_moves_in_water_alcohol() {
    let mut bench = Bench::new();
    run(&mut bench, "new filter_paper_strip");
    run(&mut bench, "add v2 water 4mL");
    run(&mut bench, "add v2 permanent_marker_ink 0.05mL");
    let water = appearance::observe(bench.vessel(VesselId(1)).unwrap()).words;
    assert!(water.contains("stays at the starting line"), "{water}");
    let peaks = chromatograph_peaks(&run(&mut bench, "chromatograph v2"));
    assert_eq!(peaks.len(), 3, "{peaks:?}");
    assert!(
        peaks
            .iter()
            .all(|(name, _, rf)| name != "ethanol" && *rf < 0.01),
        "permanent-marker dyes stay at the origin in water: {peaks:?}"
    );

    run(&mut bench, "new filter_paper_strip");
    for line in [
        "add v3 water 4mL",
        "add v3 ethanol 3mL",
        "add v3 permanent_marker_ink 0.05mL",
    ] {
        run(&mut bench, line);
    }
    let mixed = appearance::observe(bench.vessel(VesselId(2)).unwrap()).words;
    assert!(mixed.contains("visible colour zones"), "{mixed}");
    assert!(mixed.contains("water alone left the spot"), "{mixed}");
    let mixed_peaks = chromatograph_peaks(&run(&mut bench, "chromatograph v3"));
    assert!(
        mixed_peaks
            .iter()
            .any(|(name, _, rf)| name == "curcumin" && *rf > 0.5),
        "{mixed_peaks:?}"
    );
    assert!(mixed_peaks.iter().all(|(name, _, _)| name != "ethanol"));
}

#[test]
fn chlorine_at_the_mouth_reports_moistened_test_paper_red_spot_then_bleach() {
    let mut v = Vessel::new(VesselId(0), "tube");
    put(&mut v, "water", 0.277, Phase::Liquid);
    put(&mut v, "litmus_ox", 5.3e-7, Phase::Aqueous);
    put(&mut v, "Cl2", 3.8e-5, Phase::Gas);
    let id = v.id;
    let before = vec![(id, v.clone())];
    v.temperature = Kelvin(305.0);
    let mut events = Vec::new();
    apparatus_geometry::after_step(
        std::slice::from_mut(&mut v),
        &Operator::Heat {
            vessel: id,
            energy: Joules(50.0),
            source: None,
        },
        &before,
        &mut events,
    );
    let mouth_chlorine: f64 = v
        .local_regions
        .iter()
        .filter(|r| r.kind == RegionKind::MouthGas)
        .map(|r| r.product_moles("Cl2"))
        .sum();
    assert!(mouth_chlorine > 0.0, "chlorine is held at the mouth");
    let words = appearance::observe(&v).words;
    assert!(words.contains("gas opening"), "{words}");
    assert!(words.contains("red spot"), "{words}");
    assert!(
        words.contains("loses its colour as chlorine bleaches"),
        "{words}"
    );
    // The capture moves matter rather than duplicating it.
    let remaining: f64 = v
        .contents
        .iter()
        .filter(|p| p.species.0 == "Cl2" && p.phase == Phase::Gas)
        .map(|p| p.moles.0)
        .sum();
    assert!((remaining + mouth_chlorine - 3.8e-5).abs() < 1e-12);
}

#[test]
fn heated_copper_carbonate_precipitate_shows_local_dark_streak_front() {
    let mut v = Vessel::new(VesselId(0), "tube");
    put(&mut v, "water", 0.11, Phase::Liquid);
    put(&mut v, "Cu2(OH)2CO3", 3.1e-4, Phase::Solid);
    let id = v.id;
    let before = vec![(id, v.clone())];
    v.temperature = Kelvin(315.0);
    let mut events = Vec::new();
    apparatus_geometry::after_step(
        std::slice::from_mut(&mut v),
        &Operator::Heat {
            vessel: id,
            energy: Joules(200.0),
            source: None,
        },
        &before,
        &mut events,
    );
    assert!(v
        .local_regions
        .iter()
        .any(|r| r.kind == RegionKind::ReactionFront && r.label == "dark-streaks"));
    let words = appearance::observe(&v).words;
    assert!(words.contains("dark streaks"), "{words}");
}

#[test]
fn paper_state_and_mobile_phase_round_trip_serde_and_locale() {
    let mut v = Vessel::new(VesselId(0), "filter_paper_strip");
    put(&mut v, "water", 0.22, Phase::Liquid);
    put(&mut v, "ethanol", 0.051, Phase::Liquid);
    assert!(matches!(
        paper::mobile_phase(&v),
        MobilePhase::WaterEthanol { .. }
    ));
    put(&mut v, "litmus_ox", 1e-7, Phase::Aqueous);
    put(&mut v, "anthocyanin_ox", 1e-7, Phase::Aqueous);
    let json = serde_json::to_value(&v).unwrap();
    let restored: Vessel = serde_json::from_value(json).unwrap();
    assert_eq!(restored.paper_state, v.paper_state);

    let mut old = serde_json::to_value(&v).unwrap();
    old.as_object_mut().unwrap().remove("paper_state");
    let restored: Vessel = serde_json::from_value(old).unwrap();
    assert!(restored.paper_state.is_default());

    let mut bench = Bench::new();
    run(&mut bench, "new filter_paper_strip");
    run(&mut bench, "add v2 litmus 0.00005g");
    run(&mut bench, "add v2 citric_acid 0.005g");
    run(&mut bench, "look v2");
    let events = run(&mut bench, "look v2");
    let de = render_events_in(&events, Register::LV1, Locale::parse("de"));
    assert!(
        de.join("\n").contains("Lackmuspapier") || de.join("\n").contains("Lackmus"),
        "{de:?}"
    );
}
