use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use kerotakis_codex::curiosity::{
    load_manifest, ActionFamily, AgeBand, CuriosityPrompt, Disposition,
};
use kerotakis_core::script::{parse_op_typed, ParseErrorKind};
use kerotakis_core::{
    Bench, Event, PermissiveScreen, SolverRoute, SolverRouteKind, SolverRouteOutcome, SolverStack,
};
use serde::{Deserialize, Serialize};

const DEFAULT_MANIFEST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/coverage/curiosity-v1/manifest.toml"
);
const DEFAULT_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/coverage/curiosity-v1/baseline.toml"
);
const BASELINE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Serialize)]
pub(crate) struct CuriosityReport {
    schema_version: u32,
    corpus: String,
    smoke_only: bool,
    prompts: Vec<PromptResult>,
    by_observed: BTreeMap<Disposition, usize>,
    by_action: BTreeMap<ActionFamily, BTreeMap<Disposition, usize>>,
    by_material_class: BTreeMap<String, BTreeMap<Disposition, usize>>,
    by_age_band: BTreeMap<AgeBand, BTreeMap<Disposition, usize>>,
    by_owning_task: BTreeMap<String, BTreeMap<Disposition, usize>>,
    unmet_requirements: usize,
    /// WORLD/coverage: the unmet-requirement count split into the two
    /// populations it conflates. One number cannot be acted on; these two
    /// have different owners and opposite meanings.
    unmet_split: RequirementSplit,
    failures: Vec<PromptFailure>,
    baseline_drift: Vec<BaselineDrift>,
}

/// An unmet requirement is two different things wearing one label.
///
/// A prompt's `expected` is a REQUIREMENT on the engine: the grade its
/// answer must at least reach. Two populations can fail one, and they are
/// not the same event, so they are never summed.
///
/// There used to be a third — `engine_gained`, for a corpus that said
/// `missing` where the engine now answers. It is gone because its cause is
/// gone: `expected` was doing double duty as a prediction, and `missing`
/// only ever made sense in that reading. As a requirement it says the
/// engine must stay silent, which nothing does. `lint` rejects it at load
/// now, so this bucket cannot be reached; what the engine actually does is
/// the baseline's job, and the baseline is drift-gated.
#[derive(Debug, Default, Serialize)]
struct RequirementSplit {
    /// Corpus claimed an answer; the engine stood aside. Named for what was
    /// OBSERVED, not for a cause: the reason is not established here, and
    /// early evidence says these are not one thing either. A script may
    /// never reach the capability it names (four gas-test prompts test an
    /// open vessel, so the gas has left before the test runs), the
    /// capability may genuinely be absent, or the honest answer may be a
    /// negative that the engine is right to give and wrong to call
    /// `not-yet-modeled`. This is the tail worth WORKING, not a count of
    /// missing features.
    engine_stood_aside: usize,
    /// The engine answered, and the answer does not reach the grade the
    /// row requires: a required quantity came back as a hand-wave, or a
    /// required answer came back as a refusal. NOT a route difference —
    /// two answers of the same grade by different routes now MEET the
    /// requirement and are not counted at all.
    below_required_grade: usize,
}

impl RequirementSplit {
    /// Record one unmet requirement. Which population it belongs to is
    /// decided by where `Missing` sits: the engine stood aside if the
    /// requirement got nothing, and otherwise it answered below the grade
    /// the row required.
    fn record(&mut self, required: Disposition, observed: Disposition) {
        debug_assert_ne!(
            required,
            Disposition::Missing,
            "`expected` is a requirement and cannot require silence; lint rejects it at load"
        );
        match (required, observed) {
            (_, Disposition::Missing) => self.engine_stood_aside += 1,
            _ => self.below_required_grade += 1,
        }
    }
}

#[derive(Debug, Serialize)]
struct PromptResult {
    id: String,
    owning_task: String,
    expected: Option<Disposition>,
    observed: Disposition,
    reason_code: String,
    routes: Vec<SolverRoute>,
    /// Actual model-limit events, retained beside observations and routes.
    /// A qualitative phase observation must not hide an unsupported burn.
    limitations: Vec<Event>,
}

#[derive(Debug, Clone, Serialize)]
struct PromptFailure {
    id: String,
    owning_task: String,
    outcome: BaselineOutcome,
    reason_code: String,
    detail: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum BaselineOutcome {
    Computed,
    Curated,
    Qualitative,
    Boundary,
    Missing,
    SolverFailure,
    ExecutionFailure,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct BaselineObservation {
    id: String,
    owning_task: String,
    outcome: BaselineOutcome,
    reason_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct CuriosityBaseline {
    schema_version: u32,
    corpus: String,
    engine_profile: String,
    observation: Vec<BaselineObservation>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
enum BaselineDriftKind {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone, Serialize)]
struct BaselineDrift {
    id: String,
    kind: BaselineDriftKind,
    baseline: Option<BaselineObservation>,
    observed: Option<BaselineObservation>,
}

pub(crate) fn command(args: &[String], build_stack: fn() -> SolverStack) {
    if args.first().map(String::as_str) != Some("curiosity") {
        eprintln!(
            "usage: kero coverage curiosity [--json] [--smoke] [--check] \
             [--manifest FILE] [--baseline FILE] [--emit-baseline]"
        );
        std::process::exit(2);
    }
    let json = args.iter().any(|arg| arg == "--json");
    let smoke_only = args.iter().any(|arg| arg == "--smoke");
    let check = args.iter().any(|arg| arg == "--check");
    let emit_baseline = args.iter().any(|arg| arg == "--emit-baseline");
    let manifest = flag_value(args, "--manifest")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_MANIFEST));
    let baseline_path = flag_value(args, "--baseline")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_BASELINE));
    let mut report = run(&manifest, smoke_only, build_stack()).unwrap_or_else(|error| {
        eprintln!("kero coverage curiosity: {error}");
        std::process::exit(1);
    });

    if emit_baseline {
        if smoke_only {
            eprintln!("kero coverage curiosity: --emit-baseline requires the full corpus");
            std::process::exit(2);
        }
        println!(
            "{}",
            toml::to_string_pretty(&report.baseline()).expect("baseline serializes")
        );
        return;
    }

    match load_baseline(&baseline_path) {
        Ok(baseline) => match compare_baseline(&baseline, &report) {
            Ok(drift) => report.baseline_drift = drift,
            Err(error) => {
                eprintln!("kero coverage curiosity: {error}");
                std::process::exit(1);
            }
        },
        Err(error) if check => {
            eprintln!("kero coverage curiosity: {error}");
            std::process::exit(1);
        }
        Err(_) => {}
    }

    if json {
        println!(
            "{}",
            serde_json::to_string(&report).expect("coverage report serializes")
        );
    } else {
        println!(
            "curiosity {}: {} prompts{}",
            report.corpus,
            report.prompts.len(),
            if smoke_only { " (smoke)" } else { "" }
        );
        for disposition in Disposition::ALL {
            println!(
                "  {:<12} {}",
                disposition_name(disposition),
                report.by_observed[&disposition]
            );
        }
        println!("  unmet requirements: {}", report.unmet_requirements);
        // Split, because the two are not the same event: one is a
        // capability the corpus asserts and the engine does not have, the
        // other is an answer that does not reach the grade the row asks
        // for.
        println!(
            "    engine stood aside (corpus claimed it): {}",
            report.unmet_split.engine_stood_aside
        );
        println!(
            "    answered below the required grade:     {}",
            report.unmet_split.below_required_grade
        );
        // Both columns are backlog now, so both are worth naming row by
        // row. Under equality this list was seven populations long and
        // could not be read; under a floor it is short enough that the
        // reader of a CI log can see the whole tail without re-running 500
        // prompts to find out which rows it means.
        for result in report.prompts.iter().filter(|r| {
            r.expected
                .is_some_and(|required| !meets_requirement(required, r.observed))
        }) {
            println!(
                "      {} [{}] requires {}, observed {} ({})",
                result.id,
                result.owning_task,
                result.expected.map(disposition_name).unwrap_or("nothing"),
                disposition_name(result.observed),
                result.reason_code
            );
        }
        println!("  solver/runtime failures: {}", report.failures.len());
        for failure in &report.failures {
            println!(
                "    {} [{}]: {}",
                failure.id, failure.reason_code, failure.detail
            );
        }
        println!("  baseline drift: {}", report.baseline_drift.len());
        for drift in &report.baseline_drift {
            println!("    {}: {:?}", drift.id, drift.kind);
            // Both rows in full, because the reader of this line is
            // usually a CI log: the box that ran the corpus is not the
            // box the maintainer is sitting at, and a drift line that
            // names only the id sends them off to re-run 500 prompts to
            // learn what changed.
            if let Some(baseline) = &drift.baseline {
                println!(
                    "      baseline: {}",
                    serde_json::to_string(baseline).unwrap_or_default()
                );
            }
            if let Some(observed) = &drift.observed {
                println!(
                    "      observed: {}",
                    serde_json::to_string(observed).unwrap_or_default()
                );
            }
        }
    }
    if check && !report.baseline_drift.is_empty() {
        std::process::exit(1);
    }
}

pub(crate) fn run(
    manifest_path: &Path,
    smoke_only: bool,
    mut stack: SolverStack,
) -> Result<CuriosityReport, String> {
    let corpus = load_manifest(manifest_path)?;
    let problems = corpus.lint();
    if !problems.is_empty() {
        return Err(format!("corpus lint failed:\n{}", problems.join("\n")));
    }

    let mut results = Vec::new();
    let mut by_observed = Disposition::ALL
        .into_iter()
        .map(|disposition| (disposition, 0))
        .collect::<BTreeMap<_, _>>();
    let mut unmet_requirements = 0;
    let mut unmet_split = RequirementSplit::default();
    let mut failures = Vec::new();
    let mut by_action = BTreeMap::new();
    let mut by_material_class = BTreeMap::new();
    let mut by_age_band = BTreeMap::new();
    let mut by_owning_task = BTreeMap::new();
    for prompt in corpus
        .prompts
        .iter()
        .filter(|prompt| !smoke_only || corpus.is_smoke(prompt))
    {
        match execute_prompt(prompt, &mut stack) {
            Ok(result) => {
                *by_observed.entry(result.observed).or_default() += 1;
                increment_group(&mut by_action, prompt.action, result.observed);
                increment_group(
                    &mut by_material_class,
                    prompt.material_class.clone(),
                    result.observed,
                );
                increment_group(&mut by_age_band, prompt.age_band, result.observed);
                increment_group(
                    &mut by_owning_task,
                    prompt.owning_task.clone(),
                    result.observed,
                );
                // A prompt that states no requirement cannot fail to meet
                // one. Before `expected` became prescriptive, 202 prompts
                // carried `missing` here and 64 of them counted as
                // mismatches against a requirement nobody had made.
                if let Some(required) = result.expected {
                    if !meets_requirement(required, result.observed) {
                        unmet_requirements += 1;
                        unmet_split.record(required, result.observed);
                    }
                }
                results.push(result);
            }
            Err(error) => failures.push(error),
        }
    }

    Ok(CuriosityReport {
        schema_version: corpus.manifest.schema_version,
        corpus: corpus.manifest.id,
        smoke_only,
        prompts: results,
        by_observed,
        by_action,
        by_material_class,
        by_age_band,
        by_owning_task,
        unmet_requirements,
        unmet_split,
        failures,
        baseline_drift: Vec::new(),
    })
}

impl CuriosityReport {
    fn baseline(&self) -> CuriosityBaseline {
        let mut observations = BTreeMap::new();
        for prompt in &self.prompts {
            observations.insert(
                prompt.id.clone(),
                BaselineObservation {
                    id: prompt.id.clone(),
                    owning_task: prompt.owning_task.clone(),
                    outcome: prompt.observed.into(),
                    reason_code: prompt.reason_code.clone(),
                },
            );
        }
        for failure in &self.failures {
            observations.insert(
                failure.id.clone(),
                BaselineObservation {
                    id: failure.id.clone(),
                    owning_task: failure.owning_task.clone(),
                    outcome: failure.outcome,
                    reason_code: failure.reason_code.clone(),
                },
            );
        }
        CuriosityBaseline {
            schema_version: BASELINE_SCHEMA_VERSION,
            corpus: self.corpus.clone(),
            engine_profile: "kerotakis-native-v1".to_string(),
            observation: observations.into_values().collect(),
        }
    }
}

impl From<Disposition> for BaselineOutcome {
    fn from(value: Disposition) -> Self {
        match value {
            Disposition::Computed => Self::Computed,
            Disposition::Curated => Self::Curated,
            Disposition::Qualitative => Self::Qualitative,
            Disposition::Boundary => Self::Boundary,
            Disposition::Missing => Self::Missing,
        }
    }
}

fn load_baseline(path: &Path) -> Result<CuriosityBaseline, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("reading baseline {}: {error}", path.display()))?;
    let baseline: CuriosityBaseline = toml::from_str(&text)
        .map_err(|error| format!("parsing baseline {}: {error}", path.display()))?;
    if baseline.schema_version != BASELINE_SCHEMA_VERSION {
        return Err(format!(
            "baseline schema {} is unsupported (expected {BASELINE_SCHEMA_VERSION})",
            baseline.schema_version
        ));
    }
    if baseline.observation.len() != 500 {
        return Err(format!(
            "baseline has {} observations; expected exactly 500",
            baseline.observation.len()
        ));
    }
    let ids = baseline
        .observation
        .iter()
        .map(|observation| &observation.id)
        .collect::<std::collections::BTreeSet<_>>();
    if ids.len() != baseline.observation.len() {
        return Err("baseline contains duplicate prompt ids".to_string());
    }
    Ok(baseline)
}

fn compare_baseline(
    baseline: &CuriosityBaseline,
    report: &CuriosityReport,
) -> Result<Vec<BaselineDrift>, String> {
    if baseline.corpus != report.corpus {
        return Err(format!(
            "baseline corpus '{}' does not match report '{}'",
            baseline.corpus, report.corpus
        ));
    }
    let baseline_by_id = baseline
        .observation
        .iter()
        .map(|observation| (observation.id.as_str(), observation))
        .collect::<BTreeMap<_, _>>();
    let observed = report.baseline();
    let observed_by_id = observed
        .observation
        .iter()
        .map(|observation| (observation.id.as_str(), observation))
        .collect::<BTreeMap<_, _>>();
    let mut drift = Vec::new();
    for (id, observation) in &observed_by_id {
        match baseline_by_id.get(id) {
            None => drift.push(BaselineDrift {
                id: (*id).to_string(),
                kind: BaselineDriftKind::Added,
                baseline: None,
                observed: Some((*observation).clone()),
            }),
            Some(expected) if *expected != *observation => drift.push(BaselineDrift {
                id: (*id).to_string(),
                kind: BaselineDriftKind::Changed,
                baseline: Some((*expected).clone()),
                observed: Some((*observation).clone()),
            }),
            Some(_) => {}
        }
    }
    if !report.smoke_only {
        for (id, observation) in baseline_by_id {
            if !observed_by_id.contains_key(id) {
                drift.push(BaselineDrift {
                    id: id.to_string(),
                    kind: BaselineDriftKind::Removed,
                    baseline: Some(observation.clone()),
                    observed: None,
                });
            }
        }
    }
    drift.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(drift)
}

fn increment_group<K: Ord>(
    groups: &mut BTreeMap<K, BTreeMap<Disposition, usize>>,
    key: K,
    disposition: Disposition,
) {
    *groups
        .entry(key)
        .or_insert_with(|| Disposition::ALL.into_iter().map(|kind| (kind, 0)).collect())
        .entry(disposition)
        .or_default() += 1;
}

/// Water left standing takes up the room's carbon dioxide and turns slightly
/// acidic; some of it evaporates, and it cools a little by that. That happens to
/// every glass and answers no question about what else is in it.
fn water_in_the_room(event: &Event) -> bool {
    /// Water in equilibrium with air has an ionic strength of 2.3e-6 mol/kg.
    const AIRED_WATER: f64 = 5e-6;
    match event {
        Event::GasAbsorbed { species, .. } => species.0 == "CO2",
        Event::SolutionCharacterized { ionic_strength, .. } => *ionic_strength < AIRED_WATER,
        Event::VapourCarried {
            species,
            path: kerotakis_core::ops::VapourPath::Surface,
            ..
        } => species.0 == "water",
        Event::TemperatureChanged { from, to, .. } => (0.0..1.0).contains(&(from.0 - to.0)),
        _ => false,
    }
}

/// Handling and a visual description beside an explicit model limitation
/// do not become a calculation merely because their event list is nonempty.
/// Other result events remain eligible for the existing computed fallback.
fn unsupported_observation(events: &[Event]) -> Option<(Disposition, &'static str)> {
    if !events
        .iter()
        .any(|event| matches!(event, Event::NotYetModeled { .. }))
        || !events.iter().all(|event| {
            matches!(
                event,
                Event::Added { .. }
                    | Event::MaterialAdded { .. }
                    | Event::SolutionAdded { .. }
                    | Event::VesselCreated { .. }
                    | Event::WallCalibrated { .. }
                    | Event::VesselRemoved { .. }
                    | Event::Stirred { .. }
                    | Event::SolutionRouted { .. }
                    | Event::NotYetModeled { .. }
                    | Event::Observed { .. }
            ) || water_in_the_room(event)
        })
    {
        return None;
    }
    Some(
        if events
            .iter()
            .any(|event| matches!(event, Event::Observed { .. }))
        {
            (Disposition::Qualitative, "typed-observation")
        } else {
            (Disposition::Missing, "not-yet-modeled")
        },
    )
}

/// Contributions committed by the bench outside `SolverStack` still own
/// their provenance. Inspect one operator step at a time so a later gas event
/// cannot lend an earlier limitation a successful contribution.
///
/// The carbonate key has one production emitter: `carbonate_endpoint::run`
/// emits it only after committing its conservative, positive CO2 parcel. Its
/// model-boundary cause and same-vessel gas result corroborate that contract;
/// arbitrary limitations and English descriptions never create routes here.
/// This records curated provenance, not calibrated yield or scientific validity.
fn curated_event_routes(events: &[Event]) -> Vec<SolverRoute> {
    let mut owners = std::collections::BTreeSet::new();
    for event in events {
        if let Event::NotYetModeled {
            vessel,
            cause: kerotakis_core::ops::NotModelledCause::ModelBoundary,
            reason: Some(reason),
            ..
        } = event
        {
            let gas = match reason.key.as_str() {
                "not-modeled.carbonate-fast-endpoint" => "CO2",
                _ => continue,
            };
            if events.iter().any(|candidate| {
                matches!(candidate, Event::GasEvolved { vessel: owner, species, moles }
                    if owner == vessel && species.0 == gas && moles.0.is_finite() && moles.0 > 0.0)
            }) {
                owners.insert(vessel.0);
            }
        }
    }
    owners
        .into_iter()
        .map(|vessel| SolverRoute {
            solver: "carbonate-endpoint".into(),
            kind: SolverRouteKind::Curated,
            chemistry: true,
            // The single commit notice identifies the contribution. Coalesced
            // gas events may include other transfers: do not attribute their
            // event counts or quantities to this endpoint.
            outcome: SolverRouteOutcome::Succeeded { event_count: 1 },
            vessel: Some(kerotakis_core::VesselId(vessel)),
            reason: None,
        })
        .collect()
}

/// A paid, quantified physical change remains an observation when a later
/// operator honestly refuses unrelated chemistry. Heating and melting PE
/// does not establish its combustion products; neither does the combustion
/// limit erase the observed melt. Zero, unknown and nonfinite amounts carry
/// no such evidence.
fn observed_phase_change(events: &[Event]) -> bool {
    events.iter().any(|event| {
        matches!(event,
            Event::StateChanged { from, to, moles: Some(moles), .. }
                if from != to && moles.0.is_finite() && moles.0 > 0.0
        )
    })
}

/// A changed substance may supply a partial physical observation beside
/// an explicit combustion refusal. Only oxygen/nitrogen may accompany it:
/// an unrelated solvent changing phase cannot answer the chemical question.
fn single_substance_phase_observation(prompt: &CuriosityPrompt, events: &[Event]) -> bool {
    if !matches!(
        prompt.action,
        ActionFamily::HeatAndCool | ActionFamily::BurnAndOxidise
    ) {
        return false;
    }
    let air = |species: &kerotakis_core::SpeciesId| matches!(species.0.as_str(), "O2" | "N2");
    let Some((owner, added)) = events.iter().find_map(|event| match event {
        Event::Added {
            vessel, species, ..
        } if !air(species) => Some((vessel, species)),
        _ => None,
    }) else {
        return false;
    };
    if !events.iter().any(|event| {
        matches!(event,
            Event::NotYetModeled { vessel, reason: Some(reason), .. }
                if vessel == owner && reason.key == "not-modeled.combustion-no-solver"
        )
    }) {
        return false;
    }
    if events.iter().any(|event| match event {
        Event::Added {
            vessel, species, ..
        } => vessel != owner || (species != added && !air(species)),
        Event::MaterialAdded { .. } | Event::SolutionAdded { .. } => true,
        _ => false,
    }) {
        return false;
    }
    events.iter().any(|event| {
        matches!(event,
            Event::StateChanged { vessel, species, .. } if vessel == owner && species == added
        ) && observed_phase_change(std::slice::from_ref(event))
    })
}

fn execute_prompt(
    prompt: &CuriosityPrompt,
    stack: &mut SolverStack,
) -> Result<PromptResult, PromptFailure> {
    if prompt.expected == Some(Disposition::Boundary) {
        return Ok(result(
            prompt,
            Disposition::Boundary,
            prompt.boundary.as_deref().unwrap_or("declared-boundary"),
            Vec::new(),
            &[],
        ));
    }

    let mut bench = Bench::new();
    let mut events = Vec::new();
    let mut all_events = Vec::new();
    let mut routes = Vec::new();
    for (index, line) in prompt.script.iter().enumerate() {
        let op = match parse_op_typed(line) {
            Ok(Some(op)) => op,
            Ok(None) => {
                return Err(execution_failure(
                    prompt,
                    "session-command",
                    format!("line {} is not an operator", index + 1),
                ));
            }
            Err(error) => {
                return Ok(result(
                    prompt,
                    Disposition::Missing,
                    parse_reason(error.kind),
                    routes,
                    &all_events,
                ));
            }
        };
        // `last_routes` is cleared by `SolverStack::equilibrate`, so a step
        // that never equilibrates — `new`, and any other operator that only
        // touches bookkeeping — leaves the PREVIOUS step's routes standing.
        // Across prompts that is the previous PROMPT's routes, and this loop
        // then attributes them to this one. `aq-091` was classified `curated`
        // in a smoke run and `computed` in a full one, same script, because
        // the prompt that happened to run before it differed; the route it
        // was judged on belonged to its neighbour. Clearing here makes a
        // prompt's routes its own.
        stack.last_routes.clear();
        let step_events = bench
            .step_with(op, stack, &PermissiveScreen)
            .map_err(|error| {
                execution_failure(
                    prompt,
                    "bench-error",
                    format!("line {}: {error}", index + 1),
                )
            })?;
        // A prompt describes the state reached by the whole script. Earlier
        // additions may honestly be uncovered until a later command supplies
        // the solvent/reactant that makes the final state routable.
        routes.extend(curated_event_routes(&step_events));
        all_events.extend(step_events.iter().cloned());
        events = step_events;
        routes.extend(stack.last_routes.iter().cloned());
    }

    if let Some(Event::SolverFailed { solver, detail, .. }) = all_events
        .iter()
        .find(|event| matches!(event, Event::SolverFailed { .. }))
    {
        return Err(PromptFailure {
            id: prompt.id.clone(),
            owning_task: prompt.owning_task.clone(),
            outcome: BaselineOutcome::SolverFailure,
            reason_code: format!("solver-failed-{solver}"),
            detail: detail.clone(),
        });
    }
    if all_events
        .iter()
        .any(|event| matches!(event, Event::SafetyVeto { .. }))
    {
        return Ok(result(
            prompt,
            Disposition::Boundary,
            "safety-veto",
            routes,
            &all_events,
        ));
    }
    let physical_observation = single_substance_phase_observation(prompt, &all_events);
    // The note that comes with a bounded endpoint is the terms of an answer.
    let endpoint_answered = !curated_event_routes(&events).is_empty();
    if events
        .iter()
        .any(|event| matches!(event, Event::NotYetModeled { reason, .. }
            if !(endpoint_answered && reason.as_ref().is_some_and(|r| r.key.ends_with("-fast-endpoint")))))
        && !physical_observation
        && !all_events.iter().any(|event| {
            matches!(
                event,
                Event::Smelled { .. }
                    | Event::GasTested { .. }
                    | Event::FlameTest { .. }
                    | Event::DidNotIgnite { .. }
                    // KID-12: a smothered flame is an answer with a
                    // number in it, not a gap in the model.
                    | Event::FlameStarved { .. }
                    // BRD-023: so is a corrosion verdict. It is listed
                    // HERE and deliberately not in `typed_observation`
                    // below: it should stop a prompt being called
                    // `missing` when the corrosion route answered it, and
                    // it should not outrank a computed or curated route
                    // that was the real answer, because a corrosion
                    // verdict beside those is an aside about a spectator
                    // metal.
                    | Event::Corroded { .. }
                    // BRD-023: and so is a verdict about what heat has
                    // done to a plastic. Same placement and same reason
                    // as the corrosion verdict directly above: it should
                    // stop a prompt being called `missing` when the
                    // polymer route answered it, and it should not
                    // outrank a computed or curated route that was the
                    // real answer, so it is deliberately absent from
                    // `typed_observation` below.
                    | Event::PolymerHeated { .. }
                    // BRD-032: so is an adsorption split. Listed HERE
                    // and deliberately not in `typed_observation`
                    // below, for the same reason the corrosion verdict
                    // is: it should stop a prompt being called
                    // `missing` when the isotherm answered it, and it
                    // should not outrank a computed route that was the
                    // real answer.
                    | Event::Adsorbed { .. }
                    // BRD-014: and so is what a sealed cell says about
                    // its own insides. Same placement, same reason.
                    | Event::SealedCell { .. }
                    // BRD-041: "warm, with oxygen, and not burning" is an
                    // answer about a fuel, in the same class as `Inert`.
                    | Event::BelowAutoignition { .. }
                    // BRD-014.S05: a transmitted fraction is a computed
                    // answer about a material, in the same class.
                    | Event::UvAttenuated { .. }
                    // CAP-25: a seal that failed at a stated pressure is
                    // the answer to "can a sealed vessel burst?", with a
                    // number in it — not a gap beside the safety line.
                    | Event::Burst { .. }
                    // EXP-4: and so is a solid coming out of solution. A
                    // beaker of limewater that CO2 has just turned cloudy
                    // has answered "can carbon dioxide turn limewater
                    // cloudy?" — with a quantity — and it is not made
                    // unanswered by the honest note beside it that dosing a
                    // gas has no rate model in this bench. `mat-086` fell
                    // from computed to missing on exactly that pairing, with
                    // its precipitation unchanged.
                    //
                    // Listed HERE and deliberately NOT in `typed_observation`
                    // below, for the same reason as the corrosion verdict and
                    // the adsorption split above it: a precipitate should stop
                    // a prompt being called `missing`, and should never
                    // outrank a computed or curated route that was the real
                    // answer.
                    | Event::Precipitated { .. }
                    // Same class as the precipitate: an electrolysis says
                    // what formed at each electrode, with coulombs and
                    // moles. `mat-063` fell from computed to missing when the
                    // whole-step heat ledger began stating, truthfully, that
                    // an electrolysis step's heat is not modelled (the
                    // electrical work is not in that ledger). The products
                    // did not change; the note beside them is an aside.
                    | Event::Electrolysed { .. }
                    | Event::Extracted { .. }
                    | Event::Inert { .. }
                    | Event::InertInSolvent { .. }
            )
        })
    {
        return Ok(result(
            prompt,
            Disposition::Missing,
            "not-yet-modeled",
            routes,
            &all_events,
        ));
    }
    // The solver ran only to give the water its carbon dioxide from the room.
    if all_events
        .iter()
        .any(|event| matches!(event, Event::GasAbsorbed { .. }))
    {
        if let Some((observed, reason)) = unsupported_observation(&all_events) {
            return Ok(result(prompt, observed, reason, routes, &all_events));
        }
    }
    let succeeded = |kind| {
        routes.iter().any(|route| {
            route.kind == kind
                && matches!(
                    route.outcome,
                    SolverRouteOutcome::Succeeded { event_count } if event_count > 0
                )
        })
    };
    let computed_chemistry = routes.iter().any(|route| {
        route.kind == SolverRouteKind::Computed
            && route.chemistry
            && matches!(route.outcome, SolverRouteOutcome::Succeeded { .. })
    });

    let gas_test_route = routes.iter().any(|route| {
        route.solver.starts_with("gas-test:")
            && matches!(route.outcome, SolverRouteOutcome::Succeeded { event_count } if event_count > 0)
    });
    let computed_inert = all_events
        .iter()
        .any(|event| matches!(event, Event::Inert { computed: true, .. }));
    let curated_chemistry = routes.iter().any(|route| {
        route.kind == SolverRouteKind::Curated && route.chemistry
            && matches!(route.outcome, SolverRouteOutcome::Succeeded { event_count } if event_count > 0)
    });
    let physical_observation = physical_observation && !computed_chemistry && !curated_chemistry;
    if physical_observation {
        return Ok(result(
            prompt,
            Disposition::Qualitative,
            "partial-phase-observation-combustion-unmodeled",
            routes,
            &all_events,
        ));
    }
    // C1 closed-vessel combustion: a spark resolved at the `ignite` step
    // (`combustion::flame_at_spark`) burns over curated tables — fuel
    // stoichiometries, Wagman enthalpies, Zabetakis limits — without a
    // solver route, because the spark is an operator, not an equilibrium.
    // Its `ThermalEquilibrium` names that dataset; a positive release there
    // is a curated answer, exactly as the curated-combustion solver's is.
    let spark_curated = all_events.iter().any(|event| {
        matches!(
            event,
            Event::ThermalEquilibrium {
                reaction_energy_j: Some(released),
                provenance,
                ..
            } if *released > 0.0 && provenance.dataset.starts_with("kerotakis:combustion:")
        ) || matches!(
            // A refusal worked out from the same kind of table: the flame
            // temperature from heats of formation, or the vapour's limit.
            event,
            Event::DidNotIgnite {
                reason: kerotakis_core::ops::DidNotIgniteReason::SurfaceOnly
                    | kerotakis_core::ops::DidNotIgniteReason::BelowFlashPoint
                    | kerotakis_core::ops::DidNotIgniteReason::VapourTooThin,
                ..
            }
        )
    });
    let typed_observation = !spark_curated
        && (all_events.iter().any(|event| {
        matches!(
            event,
            Event::Smelled { .. }
                | Event::FlameTest { .. }
                | Event::DidNotIgnite { .. }
                | Event::InertInSolvent { .. }
        ) || matches!(event, Event::GasTested { .. }) && !gas_test_route
            || matches!(event, Event::Inert { .. }) && !computed_inert
    })
        // KID-12: a flame that never caught is a typed observation. One
        // that burned first and then ran out of air is a computed
        // result, and must not be demoted past the computed branch
        // below — this check is on `burned`, not on the event.
        || all_events.iter().any(|event| {
            matches!(event, Event::FlameStarved { burned, .. } if burned.0 <= 0.0)
        }));

    // A typed observation BESIDE a computed result does not make the row a
    // typed observation. That is KID-12's rule above, generalised from the
    // single event it was written for: a beaker that plates 0.0099 mol of
    // copper onto iron and also says, truly, that the iron itself is
    // kinetically blocked has computed something. The aside is extra, not
    // instead.
    //
    // It arrived as a REGRESSION FROM AN IMPROVEMENT, which is what makes
    // it worth fixing rather than tolerating. K40 added three copper
    // hydroxy-sulfate phases; precipitating them releases protons; the
    // solution is a little more acid; and that is enough for the
    // displacement model to add one true sentence about the overpotential
    // on iron. Same copper plated, better pH, one more honest sentence,
    // and `aq-123`, `mat-057` and `th-082` fell from computed to
    // qualitative. The only way to have kept the score would have been not
    // to model the phases. (Found by kerotakis-5f, who declined to change
    // the ordering in a commit that added species — correctly, and this is
    // that change made separately.)
    //
    // Note what this does NOT do. It does not decide whether the PROMPT's
    // question was answered; that needs the question, which lives in the
    // prompt and not in the engine, and guessing it from event kinds is
    // exactly what #362 got wrong. It decides which ROUTE produced the
    // answer, which is a fact about the engine that `routes` states
    // directly.
    //
    // Two events, and the second was found by the first not being enough.
    // `mat-057` asks which metal pair gives the largest cell voltage and
    // never plates anything — its answer is a `CellVoltage`, beside the
    // same kind of true aside about a metal. Fixing `Plated` alone moved
    // two of the three rows, and the third was the reason to look rather
    // than to declare the job done.
    //
    // And it is deliberately NARROW. The first attempt guarded the whole
    // branch with "a computed route succeeded", which moved fifteen rows
    // and raised the mismatch count — because for a smell or a gas test
    // the typed observation IS the answer, even in a beaker that also ran
    // an aqueous solve. Only the metal-plating case has an event that is
    // unambiguously the result beside an aside that is unambiguously not,
    // so only that case is claimed. The measurement said the guard was
    // wider than the evidence, which is the whole reason to measure.
    let plated_beside_an_aside = all_events.iter().any(|event| {
        matches!(
            event,
            Event::Plated { .. }
                | Event::VoltmeterRead { .. }
                | Event::CellVoltage { .. }
                | Event::AcidMetalCellVoltage { .. }
                // Electrolytic plating is plating. `mat-064` asks why
                // copper plates onto one electrode and the bench plates
                // 0.0047 mol of it, but the solvent-electrolysis path
                // reports that as `Electrolysed` rather than `Plated`.
                | Event::Electrolysed { .. }
        )
    }) && all_events.iter().all(|event| {
        !matches!(
            event,
            Event::Smelled { .. }
                | Event::GasTested { .. }
                | Event::FlameTest { .. }
                | Event::DidNotIgnite { .. }
                | Event::FlameStarved { .. }
        )
    });
    // The same "aside, not instead" rule, for the one other event that
    // is a remark rather than a result. An `Inert` fires at the step that
    // adds the substance, when it is TRUE: starch really does not dissolve
    // in cold water. The reagent arrives on a later line, and by the end of
    // the run a curated reaction has digested it. The engine cannot see the
    // future at the step it speaks, so nothing it says there is wrong — but
    // the row is graded on the whole transcript, where a curated reaction
    // ran and the remark about the starting material is no longer the
    // result.
    //
    // Narrow on purpose, in the same way and for the same reason as the
    // guard above: only a SUCCEEDED CURATED route overrides it. A computed
    // route is not enough — `bio-042` (starch + HCl + heat) and `mat-029`
    // (PET + NaOH + heat) have no curated hydrolysis, so their computed
    // route is the acid or the base speciating, not the polymer doing
    // anything, and there "the polymer is unchanged" IS the answer. Those
    // two stay qualitative, which is what they are.
    // The same "aside, not instead" rule again, and this time the aside
    // and the answer are about the SAME solid. A gram of activated
    // charcoal in dye solution truly does not dissolve, and the honesty
    // pass says so; then the isotherm computes how much of the dye it
    // holds. The remark is about the carbon's solubility and the answer
    // is about the dye's, so the first must not be allowed to file the
    // row as a typed observation and hide the second. Narrow on purpose:
    // an `Adsorbed` event is the only thing that lifts it, exactly as a
    // succeeded curated route is the only thing that lifts the clause
    // above.
    let inert_beside_an_answer = all_events
        .iter()
        .any(|event| matches!(event, Event::Inert { .. } | Event::InertInSolvent { .. }))
        && (succeeded(SolverRouteKind::Curated)
            || all_events
                .iter()
                .any(|event| matches!(event, Event::Adsorbed { .. }))
            // EXP-57: a corrosion verdict lifts it too, for exactly the
            // reason `Corroded` is kept OUT of `typed_observation` above —
            // an inert verdict standing beside one is an aside about a
            // spectator reaction, and the corrosion answer is the real one.
            //
            // They are answers to DIFFERENT questions. `Inert` here is the
            // displacement solver's verdict from the activity series
            // ("this metal will not displace that ion"); `Corroded` is the
            // corrosion route's verdict about the metal wasting. A beaker
            // can honestly get both, and letting the aside outrank the
            // answer demotes the whole prompt to `qualitative`.
            //
            // Found when open vessels started taking up CO2 from the room:
            // the water reaches its true pH 5.6 instead of 7, which is
            // acid enough to WAKE the displacement solver, which then
            // emitted an `Inert` aside that outranked six corrosion
            // prompts that had answered perfectly well. The trigger was
            // new; the fragility was already here, waiting for anything
            // that moved the pH.
            || all_events
                .iter()
                .any(|event| matches!(event, Event::Corroded { .. }))
            // EXP-9: amylase digestion used to be the curated instant row
            // this clause names ("a curated reaction has digested it"). It
            // is now the clock-driven `starch_amylase` route — a zero-order
            // rate from the cited Sigma A3176 unit definition, booked over
            // the wait — which reports a `ReactionOccurred` and no solver
            // route at all. The starch that "does not dissolve" at the
            // `add` line is then digested, so the remark is an aside again.
            // Matched on that route's own equation, not on any reaction, so
            // `bio-042`'s acid speciating beside starch stays qualitative.
            // A refused digestion (`amylase-outside-unit-conditions`,
            // `amylase-dose-not-convertible`) books no such event and
            // leaves the row where it was.
            || all_events.iter().any(|event| {
                matches!(
                    event,
                    Event::ReactionOccurred { equation, .. }
                        if equation == kerotakis_core::starch_amylase::EQUATION
                )
            }));
    if typed_observation && !plated_beside_an_aside && !inert_beside_an_answer {
        return Ok(result(
            prompt,
            Disposition::Qualitative,
            "typed-observation",
            routes,
            &all_events,
        ));
    }
    if prompt.action == ActionFamily::HandleAndInspect
        && all_events
            .iter()
            .any(|event| matches!(event, Event::Observed { .. } | Event::Measured { .. }))
        && !succeeded(SolverRouteKind::Curated)
        && !computed_chemistry
        && !succeeded(SolverRouteKind::Computed)
    {
        return Ok(result(
            prompt,
            Disposition::Qualitative,
            "typed-observation",
            routes,
            &all_events,
        ));
    }

    // This is a conservative provenance summary, not an exclusive owner:
    // a mixed answer is still partly curated. Keep every computed route
    // above (including zero-event chemistry) beside the endpoint route in
    // the serialized result; never relabel the whole answer as calculated.
    let (observed, reason) = if succeeded(SolverRouteKind::Curated) || spark_curated {
        (Disposition::Curated, "curated-route")
    } else if computed_chemistry || succeeded(SolverRouteKind::Computed) {
        (Disposition::Computed, "computed-route")
    } else if succeeded(SolverRouteKind::Qualitative) {
        (Disposition::Qualitative, "qualitative-route")
    } else if let Some(observation) = unsupported_observation(&all_events) {
        observation
    } else if !all_events.is_empty() {
        (Disposition::Computed, "typed-engine-event")
    } else {
        (Disposition::Missing, "no-applicable-model")
    };
    Ok(result(prompt, observed, reason, routes, &all_events))
}

/// Where a disposition sits on the scale a requirement is measured against.
///
/// Deliberately a PARTIAL order, in two pieces, and both pieces are load
/// bearing.
///
/// **The scale.** `Missing` < `Qualitative` < a quantified answer. A row
/// required to say something qualitative and answered with a Gibbs
/// minimisation has over-met its requirement, not failed it.
///
/// **`Computed` and `Curated` share the top rung.** They are ordered by
/// PROVENANCE, not by quality. Both examples the repo used to cite here
/// have since been settled the same way: `PhaseRouteEquilibrator` does
/// arithmetic over a curated latent heat and declares itself `Curated`
/// (2026-09-11), and `CombustionEquilibrator`, which reads an equally
/// curated table of heats of combustion, declared nothing at all until it
/// was given `Curated` too (2026-09-13). That the pair disagreed for as
/// long as it did is itself the argument: a corpus author cannot predict
/// which of the two roads a
/// vessel takes and should not be scored on guessing. The distinction is
/// not thereby discarded: `by_observed` still counts the two separately and
/// `baseline.toml` still records which one each row took, so a row moving
/// between them is still a reviewable, drift-gated event. It is only the
/// REQUIREMENT that stops caring.
///
/// **`Boundary` is not on the scale at all**, which is why this returns an
/// `Option`. A correct refusal is not a weaker or a stronger version of a
/// computed answer; it is an answer to a different question about the row.
/// Ranking it would be actively unsafe in one direction: `Boundary` is
/// produced not only by the declared-boundary short circuit at the top of
/// `execute_prompt` but by any `Event::SafetyVeto`, so an over-eager veto
/// that swallowed an ordinary dissolution question would satisfy a
/// `qualitative` floor and pass in silence. That is the worst regression
/// this bench can have, and no ordering may bless it. Boundary rows are
/// therefore compared for equality and nothing else.
fn grade(disposition: Disposition) -> Option<u8> {
    match disposition {
        Disposition::Missing => Some(0),
        Disposition::Qualitative => Some(1),
        Disposition::Computed | Disposition::Curated => Some(2),
        Disposition::Boundary => None,
    }
}

/// Whether an observation meets the requirement a row declares.
///
/// `expected` is a FLOOR, not an equality. The field is already declared to
/// be a requirement on the engine, and a requirement is met when it is
/// exceeded.
///
/// What this metric is NOT is a regression gate, and the division of labour
/// matters because a floor is blind in one direction: a row that requires
/// `qualitative` and computes today would still meet its floor after falling
/// back to `qualitative`. `baseline.toml` is what catches that, per row and
/// at higher fidelity than any grade — it records the exact outcome AND the
/// exact reason code for all 500 rows and `--check` fails on either moving.
/// So the count below is a BACKLOG ("what work is left") and baseline drift
/// is the REGRESSION GATE ("did anything move"). A second, weaker ratchet on
/// the grade would only duplicate a subset of what the baseline already
/// holds.
fn meets_requirement(required: Disposition, observed: Disposition) -> bool {
    match (grade(required), grade(observed)) {
        (Some(floor), Some(reached)) => reached >= floor,
        // At least one side is `Boundary`, which is off the scale.
        _ => required == observed,
    }
}

fn result(
    prompt: &CuriosityPrompt,
    observed: Disposition,
    reason_code: &str,
    routes: Vec<SolverRoute>,
    events: &[Event],
) -> PromptResult {
    PromptResult {
        id: prompt.id.clone(),
        owning_task: prompt.owning_task.clone(),
        expected: prompt.expected,
        observed,
        reason_code: reason_code.to_string(),
        routes,
        limitations: events
            .iter()
            .filter(|event| matches!(event, Event::NotYetModeled { .. }))
            .cloned()
            .collect(),
    }
}

fn execution_failure(prompt: &CuriosityPrompt, reason_code: &str, detail: String) -> PromptFailure {
    PromptFailure {
        id: prompt.id.clone(),
        owning_task: prompt.owning_task.clone(),
        outcome: BaselineOutcome::ExecutionFailure,
        reason_code: reason_code.to_string(),
        detail,
    }
}

fn parse_reason(kind: ParseErrorKind) -> &'static str {
    match kind {
        ParseErrorKind::UnknownSpecies => "unknown-species",
        ParseErrorKind::UnknownReaction => "unknown-reaction",
        ParseErrorKind::InvalidSyntax => "invalid-syntax",
    }
}

fn disposition_name(disposition: Disposition) -> &'static str {
    match disposition {
        Disposition::Computed => "computed",
        Disposition::Curated => "curated",
        Disposition::Qualitative => "qualitative",
        Disposition::Boundary => "boundary",
        Disposition::Missing => "missing",
    }
}

fn flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|arg| arg == flag)
        .and_then(|index| args.get(index + 1))
        .map(String::as_str)
}

#[cfg(test)]
mod tests {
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
        let result =
            execute_prompt(&original_prompt("bio-026"), &mut crate::build_stack()).unwrap();
        assert_eq!(result.observed, Disposition::Qualitative);
        assert_eq!(result.reason_code, "typed-observation");
    }

    #[test]
    fn unsupported_digestion_and_visual_inspection_are_not_computed() {
        let result =
            execute_prompt(&original_prompt("bio-041"), &mut crate::build_stack()).unwrap();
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

    use super::*;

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
}
