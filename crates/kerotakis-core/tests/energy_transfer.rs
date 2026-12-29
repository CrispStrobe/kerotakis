use kerotakis_core::script::parse_op;
use kerotakis_core::*;

#[test]
fn heat_reports_the_energy_actually_delivered_and_its_time_boundary() {
    let mut bench = Bench::new();
    bench
        .step(parse_op("add v1 water 100mL").unwrap().unwrap())
        .unwrap();
    let events = bench
        .step(parse_op("heat v1 1kJ").unwrap().unwrap())
        .unwrap();

    assert!(events.iter().any(|event| matches!(
        event,
        Event::EnergyTransferred {
            vessel: VesselId(0),
            heating: true,
            requested_j,
            delivered_j,
            time_coupled: false,
            ..
        } if (*requested_j - 1000.0).abs() < 1e-9
            && (*delivered_j - 1000.0).abs() < 1e-6
    )));
}

#[test]
fn impossible_cooling_reports_less_delivered_than_requested() {
    let mut bench = Bench::new();
    bench
        .step(parse_op("add v1 water 100mL").unwrap().unwrap())
        .unwrap();
    let events = bench
        .step(parse_op("cool v1 1000kJ").unwrap().unwrap())
        .unwrap();

    assert!(events.iter().any(|event| matches!(
        event,
        Event::EnergyTransferred {
            heating: false,
            requested_j,
            delivered_j,
            time_coupled: false,
            ..
        } if *delivered_j < *requested_j
    )));
}

#[test]
fn delivered_energy_is_rendered_by_the_engine_in_german() {
    use kerotakis_core::render::{render_event_in, Register};

    let event = Event::EnergyTransferred {
        vessel: VesselId(0),
        heating: false,
        requested_j: 5000.0,
        delivered_j: 2500.0,
        time_coupled: false,
        source: None,
        ceiling_k: None,
        sensible_j: 2500.0,
        wall_capacity_j_per_k: None,
        passes: 1,
        capped: false,
    };
    let line = render_event_in(&event, Register::LV2, Locale::parse("de"));
    assert!(line.contains("5,00 kJ angefordert"), "{line}");
    assert!(line.contains("2,50 kJ entzogen"), "{line}");
    assert!(line.contains("noch nicht gekoppelt"), "{line}");
    assert!(!line.contains("requested"), "{line}");
}

fn run_line(b: &mut Bench, line: &str) -> Vec<Event> {
    b.step(parse_op(line).unwrap().unwrap()).unwrap()
}

#[test]
fn calibrated_wall_survives_replay_and_refuses_a_loaded_vessel() {
    let mut b = Bench::new();
    for line in [
        "wall v1 -1J/K",
        "wall v1 NaNJ/K",
        "wall v1 infJ/K",
        "wall v1 12J",
        "wall v1 auto extra",
    ] {
        assert!(parse_op(line).is_err());
    }
    run_line(&mut b, "wall v1 30J/K");
    assert_eq!(b.vessels[0].heat_capacity(), 30.0);
    run_line(&mut b, "add v1 water 50mL");
    let before = serde_json::to_string(&b.vessels[0]).unwrap();
    assert!(b.step(parse_op("wall v1 0J/K").unwrap().unwrap()).is_err());
    assert_eq!(serde_json::to_string(&b.vessels[0]).unwrap(), before);
    let restored: Vessel = serde_json::from_str(&before).unwrap();
    assert_eq!(restored.wall_heat_capacity(), 30.0);
    let scene = kerotakis_core::scene::scene_vessel(&restored);
    assert!(!scene.can_calibrate_wall);
    assert_eq!(scene.calibrated_wall_j_per_k, Some(30.0));
}

#[test]
fn new_wall_participates_from_first_contact_and_replaces_porcelain() {
    let mut b = Bench::new();
    run_line(&mut b, "wall v1 auto");
    let wall = clock::wall_heat_capacity_j_per_k("beaker");
    assert_eq!(b.vessels[0].wall_heat_capacity(), wall);
    run_line(&mut b, "add v1 water 50mL @ 70C");
    let v = &b.vessels[0];
    assert!((298.15..343.15).contains(&v.temperature.0));
    assert!((v.energy_between(v.temperature.0, 343.15) - wall * 45.0).abs() < 0.01);
    run_line(&mut b, "new crucible");
    run_line(&mut b, "wall v2 auto");
    assert_eq!(
        b.vessels[1].wall_heat_capacity(),
        vessel::CRUCIBLE_WALL_HEAT_CAPACITY_J_PER_K
    );
    run_line(&mut b, "wall v2 15J/K");
    run_line(&mut b, "add v2 Cu 0.01mol");
    let initial = b.vessels[1].temperature.0;
    run_line(&mut b, "heat v2 100J");
    let v = &b.vessels[1];
    assert_eq!(v.wall_heat_capacity(), 15.0);
    assert!((v.energy_between(initial, v.temperature.0) - 100.0).abs() < 1e-5);
    assert!((6.0..6.67).contains(&(v.temperature.0 - initial)));
}

#[test]
fn cooling_debit_distinguishes_ice_from_temperature_change() {
    for wall in ["wall v1 0J/K", "wall v1 40J/K"] {
        let mut b = Bench::new();
        run_line(&mut b, wall);
        run_line(&mut b, "add v1 water 50mL");
        let initial = b.vessels[0].temperature.0;
        let mut stack = SolverStack::new(vec![
            Box::new(MixingEquilibrator),
            Box::new(StateEquilibrator),
        ]);
        let events = b
            .step_with(
                parse_op("cool v1 10kJ").unwrap().unwrap(),
                &mut stack,
                &PermissiveScreen,
            )
            .unwrap();
        let v = &b.vessels[0];
        let ice: f64 = v
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Solid)
            .map(|p| p.moles.0)
            .sum();
        assert!(ice > 0.0);
        let (delivered, sensible) = events
            .iter()
            .find_map(|e| match e {
                Event::EnergyTransferred {
                    delivered_j,
                    sensible_j,
                    ..
                } => Some((*delivered_j, *sensible_j)),
                _ => None,
            })
            .unwrap();
        assert!((delivered - 10_000.0).abs() < 0.01);
        assert!(sensible > 0.0 && sensible < delivered);
        assert!((sensible - v.energy_between(v.temperature.0, initial)).abs() < 1e-5);
    }
}

#[test]
fn dose_records_the_final_wall_for_both_directions_and_reads_legacy_logs() {
    for calibration in [None, Some(15), Some(0)] {
        let mut b = Bench::new();
        run_line(&mut b, "new crucible");
        if let Some(c) = calibration {
            run_line(&mut b, &format!("wall v2 {c}J/K"));
        }
        run_line(&mut b, "add v2 Cu 0.1mol");
        for line in ["heat v2 100J", "cool v2 50J"] {
            let events = run_line(&mut b, line);
            let dose = events
                .iter()
                .find(|e| matches!(e, Event::EnergyTransferred { .. }))
                .unwrap();
            let mut json = serde_json::to_value(dose).unwrap();
            let expected = calibration
                .map(f64::from)
                .unwrap_or(vessel::CRUCIBLE_WALL_HEAT_CAPACITY_J_PER_K);
            assert_eq!(json["wall_capacity_j_per_k"], expected);
            json.as_object_mut()
                .unwrap()
                .remove("wall_capacity_j_per_k");
            assert!(matches!(
                serde_json::from_value::<Event>(json).unwrap(),
                Event::EnergyTransferred {
                    wall_capacity_j_per_k: None,
                    ..
                }
            ));
        }
    }
}
