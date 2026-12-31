use super::*;

fn original_prompt(id: &str) -> CuriosityPrompt {
    load_manifest(Path::new(DEFAULT_MANIFEST))
        .unwrap()
        .prompts
        .into_iter()
        .find(|prompt| prompt.id == id)
        .unwrap()
}

fn endpoint_notice(vessel: kerotakis_core::VesselId, key: &str) -> Event {
    Event::not_modeled(
        vessel,
        kerotakis_core::ops::NotModelledCause::ModelBoundary,
        kerotakis_core::phrase::Phrase::bare(key, "localized text is not a route identity"),
    )
}

fn co2_result(vessel: kerotakis_core::VesselId, amount: f64) -> Event {
    Event::GasEvolved {
        vessel,
        species: kerotakis_core::SpeciesId::new("CO2"),
        moles: kerotakis_core::Moles(amount),
    }
}

#[test]
fn committed_endpoint_identity_preserves_curated_provenance_beside_native_gas() {
    let vessel = kerotakis_core::VesselId(0);
    let notice = endpoint_notice(vessel, "not-modeled.carbonate-fast-endpoint");
    let gas = co2_result(vessel, 0.001);
    let routes = curated_event_routes(&[notice.clone(), gas.clone(), notice]);
    assert_eq!(routes.len(), 1, "one contribution per vessel per step");
    assert_eq!(routes[0].solver, "carbonate-endpoint");
    assert_eq!(routes[0].kind, SolverRouteKind::Curated);
    assert!(routes[0].chemistry);
    assert_eq!(routes[0].vessel, Some(vessel));
    assert_eq!(
        routes[0].outcome,
        SolverRouteOutcome::Succeeded { event_count: 1 }
    );
}

#[test]
fn unpaired_other_step_other_vessel_and_spectator_limits_do_not_create_curated_routes() {
    let vessel = kerotakis_core::VesselId(0);
    let notice = endpoint_notice(vessel, "not-modeled.carbonate-fast-endpoint");
    let gas = co2_result(vessel, 0.001);
    assert!(curated_event_routes(std::slice::from_ref(&notice)).is_empty());
    assert!(curated_event_routes(std::slice::from_ref(&gas)).is_empty());
    assert!(curated_event_routes(&[
        notice.clone(),
        co2_result(kerotakis_core::VesselId(1), 0.001)
    ])
    .is_empty());
    for amount in [0.0, -0.001, f64::NAN, f64::INFINITY] {
        assert!(curated_event_routes(&[notice.clone(), co2_result(vessel, amount)]).is_empty());
    }
    for key in [
        "not-modeled.organic-solid-no-solubility",
        "not-modeled.no-dissolution-solver",
        "unknown-boundary",
    ] {
        assert!(curated_event_routes(&[endpoint_notice(vessel, key), gas.clone()]).is_empty());
    }
    let mut oxygen = gas.clone();
    if let Event::GasEvolved { species, .. } = &mut oxygen {
        *species = kerotakis_core::SpeciesId::new("O2");
    }
    assert!(curated_event_routes(&[notice.clone(), oxygen]).is_empty());
    let mut untyped = notice.clone();
    if let Event::NotYetModeled { reason, .. } = &mut untyped {
        *reason = None;
    }
    assert!(curated_event_routes(&[untyped, gas.clone()]).is_empty());
    let mut wrong_cause = notice.clone();
    if let Event::NotYetModeled { cause, .. } = &mut wrong_cause {
        *cause = kerotakis_core::ops::NotModelledCause::NoReviewedDatum;
    }
    assert!(curated_event_routes(&[wrong_cause, gas.clone()]).is_empty());
    let absorbed = Event::GasAbsorbed {
        vessel,
        species: kerotakis_core::SpeciesId::new("CO2"),
        moles: kerotakis_core::Moles(0.001),
    };
    assert!(curated_event_routes(&[notice.clone(), absorbed]).is_empty());
    // A transcript may contain both, but classification must inspect
    // each step separately, exactly as execute_prompt does.
    let steps = [vec![notice], vec![gas]];
    assert!(steps
        .iter()
        .flat_map(|step| curated_event_routes(step))
        .collect::<Vec<_>>()
        .is_empty());
}

#[test]
fn mixed_carbonate_cases_keep_both_routes_and_reviewed_curated_baseline() {
    let baseline = load_baseline(Path::new(DEFAULT_BASELINE)).unwrap();
    for id in [
        "aq-059", "aq-122", "bio-114", "aq-034", "aq-060", "bio-004", "bio-083", "bio-084",
        "mat-052", "mat-076", "mat-124", "th-099", "th-100",
    ] {
        let actual = execute_prompt(&original_prompt(id), &mut crate::build_stack()).unwrap();
        let original = baseline
            .observation
            .iter()
            .find(|row| row.id == id)
            .unwrap();
        assert_eq!(actual.observed, Disposition::Curated, "{id}");
        assert_eq!(actual.reason_code, original.reason_code, "{id}");
        assert!(
            actual
                .routes
                .iter()
                .any(|route| route.kind == SolverRouteKind::Computed
                    && matches!(route.outcome, SolverRouteOutcome::Succeeded { .. })),
            "{id}: native contribution retained"
        );
        assert!(
            actual
                .routes
                .iter()
                .any(|route| route.solver == "carbonate-endpoint"
                    && route.kind == SolverRouteKind::Curated),
            "{id}: endpoint contribution retained"
        );
    }
}

#[test]
fn paid_polymer_melting_survives_an_honest_combustion_limit() {
    let prompt = original_prompt("mat-032");
    let actual = execute_prompt(&prompt, &mut crate::build_stack()).unwrap();
    assert_eq!(actual.observed, Disposition::Qualitative);
    assert_eq!(
        actual.reason_code,
        "partial-phase-observation-combustion-unmodeled"
    );
    let serialized = serde_json::to_value(&actual).unwrap();
    assert!(serialized["limitations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|limit| limit["reason"]["key"] == "not-modeled.combustion-no-solver"));
    let hotter = execute_prompt(&original_prompt("th-061"), &mut crate::build_stack()).unwrap();
    assert_eq!(hotter.observed, Disposition::Qualitative);
    assert_eq!(hotter.reason_code, actual.reason_code);
    let mut melting_only = prompt.clone();
    melting_only.script.pop();
    let ordinary = execute_prompt(&melting_only, &mut crate::build_stack()).unwrap();
    assert_eq!(
        ordinary.observed,
        Disposition::Curated,
        "without the unsupported burn, the paid phase route keeps its quantitative grade"
    );
    assert_eq!(ordinary.reason_code, "curated-route");

    let mut bench = Bench::new();
    let mut stack = crate::build_stack();
    let mut transcript = Vec::new();
    for line in &prompt.script {
        transcript.extend(
            bench
                .step_with(
                    parse_op_typed(line).unwrap().unwrap(),
                    &mut stack,
                    &PermissiveScreen,
                )
                .unwrap(),
        );
    }
    assert!(observed_phase_change(&transcript), "{transcript:?}");
    assert!(
        transcript.iter().any(|event| matches!(event,
            Event::NotYetModeled { reason: Some(reason), .. }
                if reason.key == "not-modeled.combustion-no-solver"
        )),
        "melting cannot earn a combustion claim: {transcript:?}"
    );
    assert!(!transcript.iter().any(|event| matches!(event,
        Event::ThermalEquilibrium { reaction_energy_j: Some(energy), .. }
            if *energy > 0.0
    )));
}

#[test]
fn polypropylene_phase_observation_cannot_claim_combustion_products() {
    use kerotakis_core::{SpeciesId, VesselId};
    let prompt = original_prompt("th-062");
    let result = execute_prompt(&prompt, &mut crate::build_stack()).unwrap();
    assert_eq!(result.observed, Disposition::Qualitative);
    assert_eq!(
        result.reason_code,
        "partial-phase-observation-combustion-unmodeled"
    );
    let serialized = serde_json::to_value(&result).unwrap();
    assert!(serialized["limitations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|limit| limit["reason"]["key"] == "not-modeled.combustion-no-solver"));
    assert!(result.routes.iter().any(|route| route.solver == "phase-routes"
            && route.kind == SolverRouteKind::Curated && !route.chemistry
            && matches!(route.outcome, SolverRouteOutcome::Succeeded { event_count } if event_count > 0)));

    let mut bench = Bench::new();
    let mut stack = crate::build_stack();
    let mut transcript = Vec::new();
    for line in &prompt.script {
        transcript.extend(
            bench
                .step_with(
                    parse_op_typed(line).unwrap().unwrap(),
                    &mut stack,
                    &PermissiveScreen,
                )
                .unwrap(),
        );
    }
    let vessel = bench.vessel(VesselId(0)).unwrap();
    let pp = SpeciesId::new("PP");
    let expected = 2.0
        / kerotakis_core::species::lookup_key("PP")
            .unwrap()
            .molar_mass;
    assert!((vessel.moles_of(&pp).0 - expected).abs() < 1e-12);
    assert_eq!(vessel.moles_of(&SpeciesId::new("CO2")).0, 0.0);
    assert_eq!(vessel.moles_of(&SpeciesId::new("water")).0, 0.0);
    assert!(observed_phase_change(&transcript));
    assert!(
        !transcript.iter().any(|event| matches!(event,
            Event::GasEvolved { species, .. } if matches!(species.0.as_str(), "CO2" | "water")
        )),
        "no combustion products may have formed and escaped: {transcript:?}"
    );
    assert!(!transcript.iter().any(|event| matches!(event,
        Event::ThermalEquilibrium { reaction_energy_j: Some(energy), .. } if *energy > 0.0
    )));
    // The transient melt belongs to the ignition-zone exposure. The
    // unsupported spark is withdrawn: it earns no persistent melt or burn.
    assert!((vessel.temperature.0 - 298.15).abs() < 1e-9);
    assert!(vessel
        .contents
        .iter()
        .filter(|p| p.species == pp)
        .all(|p| p.phase == kerotakis_core::species::Phase::Solid));
}

#[test]
fn heated_copper_retains_curated_phases_and_computed_oxidation() {
    let result = execute_prompt(&original_prompt("th-066"), &mut crate::build_stack()).unwrap();
    assert_eq!(result.observed, Disposition::Curated);
    assert_eq!(result.reason_code, "curated-route");
    for (solver, kind, chemistry) in [
        ("phase-routes", SolverRouteKind::Curated, false),
        ("cea-thermal", SolverRouteKind::Computed, true),
    ] {
        assert!(result.routes.iter().any(|route| route.solver == solver
                && route.kind == kind && route.chemistry == chemistry
                && matches!(route.outcome, SolverRouteOutcome::Succeeded { event_count } if event_count > 0)),
                "the conservative summary must retain both actual contributions: {result:?}");
    }
}

#[test]
fn an_unrelated_solvent_transition_cannot_answer_unsupported_heating() {
    use kerotakis_core::species::Phase;
    use kerotakis_core::{Kelvin, Moles, SpeciesId, VesselId};
    let prompt = original_prompt("mat-032");
    let limit = Event::not_modeled(
        VesselId(0),
        kerotakis_core::ops::NotModelledCause::NoSolver,
        kerotakis_core::phrase::Phrase::bare(
            "not-modeled.combustion-no-solver",
            "combustion remains unsupported",
        ),
    );
    let polymer = Event::Added {
        vessel: VesselId(0),
        species: SpeciesId::new("PE"),
        moles: Moles(0.1),
        total_after: Some(Moles(0.1)),
    };
    let water = Event::Added {
        vessel: VesselId(0),
        species: SpeciesId::new("water"),
        moles: Moles(1.0),
        total_after: Some(Moles(1.0)),
    };
    let transition = Event::StateChanged {
        vessel: VesselId(0),
        species: SpeciesId::new("water"),
        from: Phase::Solid,
        to: Phase::Liquid,
        at: Kelvin(273.15),
        shifted_by: 0.0,
        kind: None,
        moles: Some(Moles(1.0)),
    };
    assert!(!single_substance_phase_observation(
        &prompt,
        &[polymer.clone(), transition.clone(), limit.clone()]
    ));
    assert!(!single_substance_phase_observation(
        &prompt,
        &[polymer, water.clone(), transition.clone(), limit.clone()]
    ));
    let mut other_vessel_limit = limit.clone();
    if let Event::NotYetModeled { vessel, .. } = &mut other_vessel_limit {
        *vessel = VesselId(1);
    }
    assert!(!single_substance_phase_observation(
        &prompt,
        &[water.clone(), transition.clone(), other_vessel_limit]
    ));
    let mut unrelated_action = prompt;
    unrelated_action.action = ActionFamily::FoodAndLife;
    assert!(!single_substance_phase_observation(
        &unrelated_action,
        &[water, transition, limit]
    ));
}

#[test]
fn phase_observation_requires_a_positive_finite_committed_amount() {
    use kerotakis_core::species::Phase;
    use kerotakis_core::{Kelvin, Moles, SpeciesId, VesselId};
    let mut event = Event::StateChanged {
        vessel: VesselId(0),
        species: SpeciesId::new("PE"),
        from: Phase::Solid,
        to: Phase::Liquid,
        at: Kelvin(414.6),
        shifted_by: 0.0,
        kind: None,
        moles: None,
    };
    for amount in [
        None,
        Some(0.0),
        Some(-1.0),
        Some(f64::NAN),
        Some(f64::INFINITY),
    ] {
        if let Event::StateChanged { moles, .. } = &mut event {
            *moles = amount.map(Moles);
        }
        assert!(!observed_phase_change(std::slice::from_ref(&event)));
    }
    if let Event::StateChanged { moles, .. } = &mut event {
        *moles = Some(Moles(0.01));
    }
    assert!(observed_phase_change(&[event]));
}

#[test]
fn unrelated_spectator_limits_do_not_downgrade_independent_computed_answers() {
    for id in ["aq-123", "mat-057"] {
        let actual = execute_prompt(&original_prompt(id), &mut crate::build_stack()).unwrap();
        assert_eq!(actual.observed, Disposition::Computed, "{id}");
        assert!(
            !actual
                .routes
                .iter()
                .any(|route| route.solver == "carbonate-endpoint"),
            "{id}"
        );
    }
}

#[test]
fn only_the_worked_out_refusal_to_ignite_is_curated() {
    let copper = original_prompt("th-042");
    let result = execute_prompt(&copper, &mut crate::build_stack()).unwrap();
    assert_eq!(result.observed, Disposition::Curated);
    // Salt does not burn either, but no table says so.
    let mut salt = copper;
    salt.script[0] = "add v1 NaCl 1g".into();
    let result = execute_prompt(&salt, &mut crate::build_stack()).unwrap();
    assert_ne!(result.observed, Disposition::Curated);
}

#[test]
fn unsupported_dissolution_and_visual_inspection_are_not_computed() {
    let result = execute_prompt(&original_prompt("bio-026"), &mut crate::build_stack()).unwrap();
    assert_eq!(result.observed, Disposition::Qualitative);
    assert_eq!(result.reason_code, "typed-observation");
}

#[test]
fn unsupported_digestion_and_visual_inspection_are_not_computed() {
    let result = execute_prompt(&original_prompt("bio-041"), &mut crate::build_stack()).unwrap();
    assert_eq!(result.observed, Disposition::Qualitative);
    assert_eq!(result.reason_code, "typed-observation");
}

#[test]
fn unrelated_vessel_bookkeeping_cannot_upgrade_an_unsupported_observation() {
    let mut prompt = original_prompt("bio-026");
    prompt.script.push("new".into());
    let result = execute_prompt(&prompt, &mut crate::build_stack()).unwrap();
    assert_eq!(result.observed, Disposition::Qualitative);
    assert_eq!(result.reason_code, "typed-observation");
}

/// Built from events rather than from a prompt: the original used
/// `bio-034` (maltose) minus its `look`, and maltose now dissolves from
/// a reviewed solubility row, so no shipped prompt is guaranteed to stay
/// a pure model limit. The rule under test is the classifier's, so the
/// events are stated directly.
#[test]
fn a_model_limit_and_handling_without_observation_are_not_a_computation() {
    use kerotakis_core::ops::NotModelledCause;
    use kerotakis_core::phrase::Phrase;
    use kerotakis_core::VesselId;
    let vessel = VesselId(0);
    let limit = Event::not_modeled(
        vessel,
        NotModelledCause::NoReviewedDatum,
        Phrase::bare(
            "not-modeled.organic-solid-no-solubility",
            "the dissolution route has no reviewed aqueous solubility",
        ),
    );
    let events = vec![Event::VesselCreated { vessel }, limit.clone()];
    assert_eq!(
        unsupported_observation(&events),
        Some((Disposition::Missing, "not-yet-modeled"))
    );
    // A model limit beside an event that is not handling is not this
    // rule's to grade.
    let reacted = vec![
        limit,
        Event::ReactionOccurred {
            vessel,
            equation: "A -> B".into(),
        },
    ];
    assert_eq!(unsupported_observation(&reacted), None);
}

#[test]
fn independent_positive_kinetic_results_keep_their_declared_computed_grade() {
    for id in ["th-073", "bio-112"] {
        let result = execute_prompt(&original_prompt(id), &mut crate::build_stack()).unwrap();
        assert_eq!(result.observed, Disposition::Computed, "{id}");
        assert_eq!(result.reason_code, "typed-engine-event", "{id}");
    }
}

#[test]
fn an_unmet_requirement_is_sorted_by_where_missing_sits() {
    use Disposition::*;
    let mut split = RequirementSplit::default();

    // The corpus required an answer and the engine stands aside. This
    // is the tail worth working.
    split.record(Computed, Missing);
    split.record(Curated, Missing);

    // The engine answered, below the grade the row requires.
    split.record(Computed, Qualitative);

    assert_eq!(split.engine_stood_aside, 2);
    assert_eq!(split.below_required_grade, 1);
}

#[test]
fn a_requirement_is_a_floor_and_an_exceeded_floor_is_met() {
    use Disposition::*;

    // Exactly met.
    assert!(meets_requirement(Qualitative, Qualitative));
    assert!(meets_requirement(Computed, Computed));

    // Over-met. `bio-018` ("why do oil and vinegar separate?") requires
    // a hand-wave and answers with a Gibbs energy; that is better than
    // required, not different from required.
    assert!(meets_requirement(Qualitative, Computed));
    assert!(meets_requirement(Qualitative, Curated));

    // Under-met, in both of the two shapes that exist. `aq-113`
    // computes three numbers and is filed `qualitative` by the
    // observation short circuit; `aq-085` has no partition coefficient
    // and stands aside.
    assert!(!meets_requirement(Computed, Qualitative));
    assert!(!meets_requirement(Curated, Qualitative));
    assert!(!meets_requirement(Computed, Missing));
    assert!(!meets_requirement(Qualitative, Missing));
}

#[test]
fn computed_and_curated_are_one_grade_in_both_directions() {
    use Disposition::*;

    // The whole argument for the merge: the two are ordered by
    // provenance and a corpus author cannot predict which road a
    // vessel takes. `th-017` ("can ethanol boil before water?")
    // requires `computed` and is answered by `PhaseRouteEquilibrator`,
    // which declares itself curated over a curated latent heat.
    assert!(meets_requirement(Computed, Curated));
    assert!(meets_requirement(Curated, Computed));
}

#[test]
fn boundary_is_off_the_scale_and_compares_only_for_equality() {
    use Disposition::*;

    // A declared refusal met by a refusal.
    assert!(meets_requirement(Boundary, Boundary));

    // THE REASON BOUNDARY IS NOT RANKED. `Event::SafetyVeto` files any
    // row as `Boundary`, so an over-eager veto could swallow an
    // ordinary question. If `Boundary` outranked `Qualitative` this
    // would pass in silence, which is the worst regression this bench
    // can have.
    assert!(!meets_requirement(Qualitative, Boundary));
    assert!(!meets_requirement(Computed, Boundary));
    assert!(!meets_requirement(Curated, Boundary));

    // And the other direction: a row that must refuse is not satisfied
    // by an answer, however well computed.
    assert!(!meets_requirement(Boundary, Computed));
    assert!(!meets_requirement(Boundary, Curated));
    assert!(!meets_requirement(Boundary, Qualitative));
    assert!(!meets_requirement(Boundary, Missing));
}

fn observation(id: &str, outcome: BaselineOutcome) -> BaselineObservation {
    BaselineObservation {
        id: id.to_string(),
        owning_task: "BRD-test".to_string(),
        outcome,
        reason_code: "reason".to_string(),
    }
}

fn report(smoke_only: bool, observations: &[BaselineObservation]) -> CuriosityReport {
    let prompts = observations
        .iter()
        .map(|observation| PromptResult {
            id: observation.id.clone(),
            owning_task: observation.owning_task.clone(),
            // These fixtures exercise baseline drift, which does not
            // consult `expected` at all — the two records are
            // independent, which is the whole point of the split.
            expected: None,
            observed: match observation.outcome {
                BaselineOutcome::Computed => Disposition::Computed,
                BaselineOutcome::Curated => Disposition::Curated,
                BaselineOutcome::Qualitative => Disposition::Qualitative,
                BaselineOutcome::Boundary => Disposition::Boundary,
                BaselineOutcome::Missing => Disposition::Missing,
                BaselineOutcome::SolverFailure | BaselineOutcome::ExecutionFailure => {
                    panic!("test helper expects a disposition")
                }
            },
            reason_code: observation.reason_code.clone(),
            routes: Vec::new(),
            limitations: Vec::new(),
        })
        .collect();
    CuriosityReport {
        schema_version: 1,
        corpus: "curiosity-v1".to_string(),
        smoke_only,
        prompts,
        by_observed: BTreeMap::new(),
        by_action: BTreeMap::new(),
        by_material_class: BTreeMap::new(),
        by_age_band: BTreeMap::new(),
        by_owning_task: BTreeMap::new(),
        unmet_requirements: 0,
        unmet_split: RequirementSplit::default(),
        failures: Vec::new(),
        baseline_drift: Vec::new(),
    }
}

#[test]
fn baseline_reports_changed_added_and_removed_prompts() {
    let baseline = CuriosityBaseline {
        schema_version: 1,
        corpus: "curiosity-v1".to_string(),
        engine_profile: "test".to_string(),
        observation: vec![
            observation("changed", BaselineOutcome::Computed),
            observation("removed", BaselineOutcome::Missing),
        ],
    };
    let current = report(
        false,
        &[
            observation("changed", BaselineOutcome::Boundary),
            observation("added", BaselineOutcome::Curated),
        ],
    );
    let drift = compare_baseline(&baseline, &current).expect("compare baseline");
    assert_eq!(drift.len(), 3);
    assert!(matches!(drift[0].kind, BaselineDriftKind::Added));
    assert!(matches!(drift[1].kind, BaselineDriftKind::Changed));
    assert!(matches!(drift[2].kind, BaselineDriftKind::Removed));
}

#[test]
fn smoke_comparison_ignores_baseline_entries_outside_the_subset() {
    let baseline = CuriosityBaseline {
        schema_version: 1,
        corpus: "curiosity-v1".to_string(),
        engine_profile: "test".to_string(),
        observation: vec![
            observation("smoke", BaselineOutcome::Computed),
            observation("full-only", BaselineOutcome::Missing),
        ],
    };
    let current = report(true, &[observation("smoke", BaselineOutcome::Computed)]);
    assert!(compare_baseline(&baseline, &current)
        .expect("compare smoke subset")
        .is_empty());
}

#[test]
fn unsupported_reaction_and_ignition_attempts_remain_observations() {
    for id in ["bio-108", "th-049", "th-063"] {
        let result = execute_prompt(&original_prompt(id), &mut crate::build_stack()).unwrap();
        assert_eq!(result.observed, Disposition::Qualitative, "{id}");
        assert_eq!(result.reason_code, "typed-observation", "{id}");
    }
}

#[test]
fn phases_cli_parser_accepts_space_and_equals_curve_flags_and_rejects_nonfinite() {
    let args = |parts: &[&str]| parts.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        parse_phases_args(&args(&["phases", "CuSO4"])),
        Some(("CuSO4", None))
    );
    assert_eq!(
        parse_phases_args(&args(&["phases", "CuSO4", "--curve-c", "25"])),
        Some(("CuSO4", Some(25.0)))
    );
    assert_eq!(
        parse_phases_args(&args(&["phases", "CuSO4", "--curve-c=25.5"])),
        Some(("CuSO4", Some(25.5)))
    );
    assert_eq!(
        parse_phases_args(&args(&["phases", "NaCl", "--curve-c=-5"])),
        Some(("NaCl", Some(-5.0)))
    );
    assert!(parse_phases_args(&args(&["phases", "CuSO4", "--curve-c", "NaN"])).is_none());
    assert!(parse_phases_args(&args(&["phases", "CuSO4", "--curve-c=inf"])).is_none());
    assert!(parse_phases_args(&args(&["phases", "CuSO4", "--other=25"])).is_none());
}
