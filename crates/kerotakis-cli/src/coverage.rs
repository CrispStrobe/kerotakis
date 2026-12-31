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

fn parse_phases_args(args: &[String]) -> Option<(&str, Option<f64>)> {
    let parse_finite = |raw: &str| raw.parse::<f64>().ok().filter(|v| v.is_finite());
    match args {
        [_, key] => Some((key.as_str(), None)),
        [_, key, flag, value] if flag == "--curve-c" => {
            Some((key.as_str(), Some(parse_finite(value)?)))
        }
        [_, key, flag_value] => {
            let value = flag_value.strip_prefix("--curve-c=")?;
            Some((key.as_str(), Some(parse_finite(value)?)))
        }
        _ => None,
    }
}

pub(crate) fn command(args: &[String], build_stack: fn() -> SolverStack) {
    if args.first().map(String::as_str) == Some("phases") {
        use kerotakis_phreeqc::phase_selection::{selection, selection_at_curve_c};
        let report = parse_phases_args(args).and_then(|(key, curve_c)| match curve_c {
            Some(c) => selection_at_curve_c(key, c),
            None => selection(key),
        });
        if let Some(report) = report {
            println!(
                "{}",
                serde_json::to_string_pretty(&report).expect("phase report serializes")
            );
            return;
        }
        eprintln!(
            "usage: kero coverage phases SOLID [--curve-c CELSIUS] (within the salt curve range)"
        );
        std::process::exit(2);
    }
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
mod tests;
